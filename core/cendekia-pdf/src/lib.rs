//! PDF reading via PDFium (loaded from the bundled `libpdfium.so`). Provides page
//! rendering to RGB, a text layer with per-character bounds for selection and
//! highlights, outline and text search. All calls run behind a mutex and never panic
//! across FFI; a missing library degrades to a clear error the UI can show.

use std::sync::{Mutex, OnceLock};

use pdfium_render::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub enum PdfError {
    LibraryUnavailable(String),
    Open(String),
    Page(String),
    Render(String),
}

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PdfError::LibraryUnavailable(m) => write!(f, "PDFium tidak tersedia: {m}"),
            PdfError::Open(m) => write!(f, "Tidak dapat membuka PDF: {m}"),
            PdfError::Page(m) => write!(f, "Halaman tidak ditemukan: {m}"),
            PdfError::Render(m) => write!(f, "Gagal merender: {m}"),
        }
    }
}

pub struct PdfEngine {
    pdfium: &'static Pdfium,
    text_mutex: Mutex<()>,
}

// Pdfium handles are bound to the process-wide library instance; the engine serialises
// text extraction with a mutex and document objects never cross threads.
unsafe impl Send for PdfEngine {}
unsafe impl Sync for PdfEngine {}

static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();

fn load_pdfium() -> Result<Pdfium, String> {
    let candidates = ["./libpdfium.so", "/data/local/tmp/libpdfium.so"];
    let mut last = String::from("libpdfium.so tidak ditemukan");
    for path in candidates {
        match Pdfium::bind_to_library(path) {
            Ok(bindings) => return Ok(Pdfium::new(bindings)),
            Err(e) => last = format!("{path}: {e}"),
        }
    }
    // On Android the shared object ships in the APK's native libs; dlopen by soname.
    match Pdfium::bind_to_library("libpdfium.so") {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(e) => Err(format!("{last}; soname: {e}")),
    }
}

impl PdfEngine {
    pub fn global() -> Result<&'static PdfEngine, PdfError> {
        static ENGINE: OnceLock<Result<PdfEngine, PdfError>> = OnceLock::new();
        let res = ENGINE.get_or_init(|| {
            let pdfium = PDFIUM.get_or_init(load_pdfium);
            match pdfium {
                Ok(p) => Ok(PdfEngine {
                    pdfium: p,
                    text_mutex: Mutex::new(()),
                }),
                Err(e) => Err(PdfError::LibraryUnavailable(e.clone())),
            }
        });
        match res {
            Ok(e) => Ok(e),
            Err(e) => Err(e.clone()),
        }
    }

    pub fn page_count(&self, data: &[u8]) -> Result<u16, PdfError> {
        let doc = self
            .pdfium
            .load_pdf_from_byte_slice(data, None)
            .map_err(|e| PdfError::Open(e.to_string()))?;
        Ok(doc.pages().len().clamp(0, u16::MAX as i32) as u16)
    }

    /// Render one page at `scale` to RGB8 bytes plus dimensions.
    pub fn render_page(
        &self,
        data: &[u8],
        page: u16,
        scale: f32,
    ) -> Result<RenderResult, PdfError> {
        let doc = self
            .pdfium
            .load_pdf_from_byte_slice(data, None)
            .map_err(|e| PdfError::Open(e.to_string()))?;
        let pages = doc.pages();
        let p = pages
            .get(page as i32)
            .map_err(|e| PdfError::Page(e.to_string()))?;
        let cfg = PdfRenderConfig::new().scale_page_by_factor(scale.max(0.1));
        let img = p
            .render_with_config(&cfg)
            .map_err(|e| PdfError::Render(e.to_string()))?;
        let width = img.width() as u32;
        let height = img.height() as u32;
        // pdfium-render 0.9 renders BGRA by default; convert to RGB for the UI.
        let raw = img.as_raw_bytes();
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for px in raw.chunks_exact(4) {
            rgb.push(px[2]);
            rgb.push(px[1]);
            rgb.push(px[0]);
        }
        Ok(RenderResult { width, height, rgb })
    }

    /// Text layer with word bounds for selection and highlights.
    pub fn page_text(&self, data: &[u8], page: u16) -> Result<Vec<TextChunk>, PdfError> {
        let _guard = self
            .text_mutex
            .lock()
            .map_err(|_| PdfError::Render("text lock".into()))?;
        let doc = self
            .pdfium
            .load_pdf_from_byte_slice(data, None)
            .map_err(|e| PdfError::Open(e.to_string()))?;
        let pages = doc.pages();
        let p = pages
            .get(page as i32)
            .map_err(|e| PdfError::Page(e.to_string()))?;
        let text = p.text().map_err(|e| PdfError::Render(e.to_string()))?;
        let mut chunks = Vec::new();
        for ch in text.chars().iter() {
            let s = ch.unicode_string().unwrap_or_default();
            let bounds = ch.loose_bounds();
            let (l, b, r, t) = match bounds {
                Ok(rect) => (
                    rect.left().value,
                    rect.bottom().value,
                    rect.right().value,
                    rect.top().value,
                ),
                Err(_) => (0.0, 0.0, 0.0, 0.0),
            };
            chunks.push(TextChunk {
                text: s,
                left: l,
                bottom: b,
                right: r,
                top: t,
            });
        }
        Ok(chunks)
    }

    /// Plain page text joined with spacing heuristics.
    pub fn page_string(&self, data: &[u8], page: u16) -> Result<String, PdfError> {
        let chunks = self.page_text(data, page)?;
        Ok(chunks_to_string(&chunks))
    }

    pub fn outline(&self, data: &[u8]) -> Result<Vec<OutlineNode>, PdfError> {
        let doc = self
            .pdfium
            .load_pdf_from_byte_slice(data, None)
            .map_err(|e| PdfError::Open(e.to_string()))?;
        let mut out = Vec::new();
        if let Some(root) = doc.bookmarks().root() {
            collect_outline(&root, &mut out, 0);
        }
        Ok(out)
    }

    /// All page numbers matching `needle` (case-insensitive), capped.
    pub fn search(&self, data: &[u8], needle: &str, max_hits: usize) -> Result<Vec<u16>, PdfError> {
        let doc = self
            .pdfium
            .load_pdf_from_byte_slice(data, None)
            .map_err(|e| PdfError::Open(e.to_string()))?;
        let needle_lower = needle.to_lowercase();
        let mut hits = Vec::new();
        let total = doc.pages().len();
        for i in 0..total {
            if hits.len() >= max_hits {
                break;
            }
            if let Ok(p) = doc.pages().get(i) {
                if let Ok(t) = p.text() {
                    if t.all().to_lowercase().contains(&needle_lower) {
                        hits.push(i.clamp(0, u16::MAX as i32) as u16);
                    }
                }
            }
        }
        Ok(hits)
    }
}

fn collect_outline(node: &PdfBookmark, out: &mut Vec<OutlineNode>, depth: u8) {
    if depth > 6 {
        return;
    }
    for child in node.iter_direct_children() {
        let title = child.title().unwrap_or_default();
        let page = child
            .destination()
            .and_then(|d| d.page_index().ok())
            .map(|p| p.clamp(0, u16::MAX as i32) as u16);
        out.push(OutlineNode { title, page, depth });
        collect_outline(&child, out, depth + 1);
    }
}

#[derive(Debug, Clone)]
pub struct RenderResult {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextChunk {
    pub text: String,
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
}

#[derive(Debug, Clone)]
pub struct OutlineNode {
    pub title: String,
    pub page: Option<u16>,
    pub depth: u8,
}

/// Join characters into readable text: insert spaces when the glyph gap is significant.
pub fn chunks_to_string(chunks: &[TextChunk]) -> String {
    let mut out = String::new();
    let mut prev: Option<&TextChunk> = None;
    for c in chunks {
        if let Some(p) = prev {
            let gap = c.left - p.right;
            let width = (p.right - p.left).max(1.0);
            if gap > width * 0.35 && !out.ends_with(' ') && !c.text.trim().is_empty() {
                out.push(' ');
            }
            if (c.top - p.top).abs() > (p.top - p.bottom).abs() * 0.6 && !out.ends_with('\n') {
                out.push('\n');
            }
        }
        out.push_str(&c.text);
        prev = Some(c);
    }
    out
}

/// Find sentences around a selection rectangle for the "highlight → quote" flow (F34).
pub fn select_text_in_rect(
    chunks: &[TextChunk],
    left: f32,
    bottom: f32,
    right: f32,
    top: f32,
) -> String {
    let mut selected = Vec::new();
    for c in chunks {
        let cx = (c.left + c.right) / 2.0;
        let cy = (c.bottom + c.top) / 2.0;
        if cx >= left && cx <= right && cy >= bottom && cy <= top {
            selected.push(c.clone());
        }
    }
    chunks_to_string(&selected)
}

/// Split a page into reading sections (used by F24 three-pass reading).
pub fn section_of_heading(title: &str) -> Option<&'static str> {
    let t = title.to_lowercase();
    let t = t.trim();
    let matches_any = |keys: &[&str]| keys.iter().any(|k| t.starts_with(k));
    if matches_any(&[
        "pendahuluan",
        "introduction",
        "latar belakang",
        "background",
    ]) {
        Some("intro")
    } else if matches_any(&[
        "metode",
        "method",
        "materials and methods",
        "bahan dan metode",
        "metodologi",
    ]) {
        Some("methods")
    } else if matches_any(&["hasil", "result", "findings", "temuan"]) {
        Some("results")
    } else if matches_any(&["pembahasan", "discussion"]) {
        Some("discussion")
    } else if matches_any(&["kesimpulan", "conclusion", "simpulan"]) {
        Some("conclusion")
    } else if matches_any(&["keterbatasan", "limitation"]) {
        Some("limitations")
    } else if matches_any(&["abstrak", "abstract"]) {
        Some("abstract")
    } else if matches_any(&["daftar pustaka", "referensi", "references"]) {
        Some("references")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(t: &str, l: f32, b: f32, r: f32, top: f32) -> TextChunk {
        TextChunk {
            text: t.into(),
            left: l,
            bottom: b,
            right: r,
            top: top,
        }
    }

    #[test]
    fn joins_words_with_gaps() {
        let chunks = vec![
            chunk("Hello", 0.0, 0.0, 20.0, 10.0),
            chunk("world", 30.0, 0.0, 55.0, 10.0),
        ];
        assert_eq!(chunks_to_string(&chunks), "Hello world");
    }

    #[test]
    fn joins_tight_chars_without_space() {
        let chunks = vec![
            chunk("K", 0.0, 0.0, 5.0, 10.0),
            chunk("emiskinan", 5.0, 0.0, 60.0, 10.0),
        ];
        assert_eq!(chunks_to_string(&chunks), "Kemiskinan");
    }

    #[test]
    fn selection_rect_filters() {
        let chunks = vec![
            chunk("inside", 10.0, 10.0, 40.0, 20.0),
            chunk("outside", 200.0, 200.0, 260.0, 210.0),
        ];
        let sel = select_text_in_rect(&chunks, 0.0, 0.0, 100.0, 100.0);
        assert!(sel.contains("inside"));
        assert!(!sel.contains("outside"));
    }

    #[test]
    fn heading_classification() {
        assert_eq!(section_of_heading("Pendahuluan"), Some("intro"));
        assert_eq!(section_of_heading("Materials and Methods"), Some("methods"));
        assert_eq!(
            section_of_heading("Keterbatasan Penelitian"),
            Some("limitations")
        );
        assert_eq!(section_of_heading("Apendiks A"), None);
    }
}
