//! DOCX reading/writing. Reads `word/document.xml` from the ZIP with zip-bomb and
//! path-traversal protection, extracts paragraph text (for F41 and F50 word counts).

use std::io::{Cursor, Read};

use cendekia_sources::error::{Error, Result};
use zip::ZipArchive;

const MAX_UNCOMPRESSED: u64 = 80 * 1024 * 1024;

pub fn read_document_xml(bytes: &[u8]) -> Result<String> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| Error::Parse(format!("docx: {e}")))?;
    let mut total = 0u64;
    let mut doc = None;
    for i in 0..archive.len() {
        let mut f = archive
            .by_index(i)
            .map_err(|e| Error::Parse(format!("docx entry: {e}")))?;
        let name = f.name().to_string();
        if name.contains("..") {
            return Err(Error::Parse("docx: path traversal rejected".into()));
        }
        total += f.size();
        if total > MAX_UNCOMPRESSED {
            return Err(Error::TooLarge);
        }
        if name == "word/document.xml" {
            let mut s = String::new();
            f.read_to_string(&mut s)
                .map_err(|e| Error::Parse(format!("docx read: {e}")))?;
            doc = Some(s);
        }
    }
    doc.ok_or_else(|| Error::Parse("docx: word/document.xml tidak ditemukan".into()))
}

/// Strip any namespace prefix from an XML element name (`w:p` → `p`, `w:pStyle` → `pStyle`).
fn local_name(raw: &[u8]) -> String {
    let full = String::from_utf8_lossy(raw).to_string();
    match full.rsplit_once(':') {
        Some((_, local)) => local.to_string(),
        None => full,
    }
}

/// Extract paragraphs (with heading style names) in document order.
pub fn paragraphs(xml: &str) -> Vec<DocParagraph> {
    let mut out = Vec::new();
    let mut cur_text = String::new();
    let mut cur_style = String::new();
    let mut in_para = false;
    let mut in_style = false;
    let mut in_text = false;
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(e)) => {
                let local = local_name(e.name().as_ref());
                match local.as_str() {
                    "p" => {
                        in_para = true;
                        cur_text.clear();
                        cur_style.clear();
                    }
                    "pStyle" => {
                        in_style = true;
                        for a in e.attributes().flatten() {
                            if a.key.as_ref() == b"w:val" {
                                cur_style = String::from_utf8_lossy(&a.value).to_string();
                            }
                        }
                    }
                    "t" => in_text = true,
                    "tab" => cur_text.push('\t'),
                    _ => {}
                }
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                // Self-closing elements: <w:pStyle w:val="Heading1"/> is the usual form.
                let local = local_name(e.name().as_ref());
                match local.as_str() {
                    "pStyle" => {
                        for a in e.attributes().flatten() {
                            if a.key.as_ref() == b"w:val" {
                                cur_style = String::from_utf8_lossy(&a.value).to_string();
                            }
                        }
                    }
                    "tab" => cur_text.push('\t'),
                    _ => {}
                }
            }
            Ok(quick_xml::events::Event::Text(t)) => {
                if in_text {
                    cur_text.push_str(&t.unescape().unwrap_or_default());
                }
            }
            Ok(quick_xml::events::Event::End(e)) => {
                let local = local_name(e.name().as_ref());
                match local.as_str() {
                    "p" => {
                        if in_para {
                            out.push(DocParagraph {
                                text: cur_text.trim().to_string(),
                                style: cur_style.clone(),
                            });
                            in_para = false;
                        }
                    }
                    "pStyle" => in_style = false,
                    "t" => in_text = false,
                    _ => {}
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(_) => {
                return Vec::new();
            }
        }
        let _ = in_style;
        buf.clear();
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocParagraph {
    pub text: String,
    pub style: String,
}

pub fn full_text(xml: &str) -> String {
    paragraphs(xml)
        .into_iter()
        .map(|p| p.text)
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn word_count(xml: &str) -> usize {
    full_text(xml).split_whitespace().count()
}

/// Build a minimal valid DOCX from body XML (used by reference-list export).
pub fn build_docx(body_xml: &str) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let cursor = Cursor::new(&mut out);
        let mut zip = zip::ZipWriter::new(cursor);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        use std::io::Write;
        zip.start_file("[Content_Types].xml", opts).ok();
        zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#).ok();
        zip.start_file("_rels/.rels", opts).ok();
        zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#).ok();
        zip.start_file("word/document.xml", opts).ok();
        let doc = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body_xml}</w:body></w:document>"#
        );
        zip.write_all(doc.as_bytes()).ok();
        zip.finish().ok();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
      <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Pendahuluan</w:t></w:r></w:p>
      <w:p><w:r><w:t>Penelitian ini membahas kemiskinan di Aceh.</w:t></w:r></w:p>
      <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Daftar Pustaka</w:t></w:r></w:p>
      <w:p><w:r><w:t>Santoso, B. (2020). Analisis Kemiskinan. Jurnal.</w:t></w:r></w:p>
    </w:body></w:document>"#;

    #[test]
    fn extracts_paragraphs_and_styles() {
        let ps = paragraphs(XML);
        assert_eq!(ps.len(), 4);
        assert_eq!(ps[0].style, "Heading1");
        assert_eq!(ps[2].text, "Daftar Pustaka");
    }

    #[test]
    fn builds_readable_docx() {
        let bytes = build_docx("<w:p><w:r><w:t>Hello</w:t></w:r></w:p>");
        let xml = read_document_xml(&bytes).unwrap();
        assert!(xml.contains("Hello"));
        assert_eq!(paragraphs(&xml)[0].text, "Hello");
    }

    #[test]
    fn rejects_non_zip() {
        assert!(read_document_xml(b"not a zip").is_err());
    }
}
