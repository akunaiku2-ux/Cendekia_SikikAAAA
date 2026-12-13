//! F51 editable, clonable structure checklists. Templates live as JSON assets under
//! data/checklists/; this module stores user clones and item progress.

use rusqlite::{params, Connection};

/// Built-in templates (mirrored in data/checklists/*.json for provenance/versioning).
pub const TEMPLATES: &[(&str, &str, &[&str])] = &[
    (
        "skripsi-kuantitatif",
        "Skripsi kuantitatif",
        &[
            "Judul dan latar belakang masalah",
            "Rumusan masalah dan hipotesis",
            "Kajian teori dan penelitian relevan",
            "Kerangka konseptual",
            "Metode: desain, populasi, sampel, instrumen",
            "Uji validitas dan reliabilitas instrumen",
            "Analisis data dan uji asumsi",
            "Hasil dan pembahasan",
            "Kesimpulan, keterbatasan, saran",
            "Daftar pustaka konsisten dengan gaya sitasi",
            "Lampiran instrumen dan izin penelitian",
        ],
    ),
    (
        "skripsi-kualitatif",
        "Skripsi kualitatif",
        &[
            "Fokus dan pertanyaan penelitian",
            "Latar belakang dan fenomena",
            "Landasan teori dan state of the art",
            "Desain penelitian (studi kasus/etnografi/phenomenology)",
            "Lokasi, informan, teknik cuplikan",
            "Teknik pengumpulan data dan etika",
            "Triangulasi dan keabsahan data",
            "Analisis data (coding, tema)",
            "Hasil: temuan tema dan kutipan",
            "Pembahasan dengan literatur",
            "Kesimpulan dan rekomendasi",
        ],
    ),
    (
        "mixed-methods",
        "Skripsi mixed methods",
        &[
            "Rumusan masalah kuantitatif dan kualitatif",
            "Desain mixed methods (eksplanatori/eksploratori)",
            "Instrumen kuantitatif tervalidasi",
            "Panduan wawancara kualitatif",
            "Prosedur integrasi data",
            "Analisis statistik dan tematik",
            "Meta-inferensi dan pembahasan",
            "Etika dan izin penelitian",
        ],
    ),
    (
        "artikel-imrad",
        "Artikel jurnal (IMRaD)",
        &[
            "Abstrak terstruktur",
            "Pendahuluan: celah dan tujuan",
            "Metode: cukup detail untuk replikasi",
            "Hasil tanpa interpretasi berlebih",
            "Pembahasan: bukti, perbandingan, keterbatasan",
            "Kesimpulan dan kontribusi",
            "Pernyataan pendanaan, konflik kepentingan, ketersediaan data",
            "Referensi sesuai gaya jurnal",
        ],
    ),
    (
        "proposal-penelitian",
        "Proposal penelitian",
        &[
            "Latar belakang dan urgensi",
            "Rumusan masalah",
            "Tujuan dan manfaat",
            "Tinjauan pustaka dan kebaruan",
            "Metode penelitian",
            "Jadwal dan anggaran",
            "Daftar pustaka",
        ],
    ),
    (
        "slr-ringan",
        "Tinjauan pustaka sistematis ringan",
        &[
            "Pertanyaan tinjauan (PICO/SPIDER)",
            "Protokol pencarian dan basis data",
            "Kata kunci dan ekspresi pencarian",
            "Kriteria inklusi/eksklusi",
            "Proses seleksi dan diagram alur",
            "Ekstraksi data",
            "Penilaian kualitas studi",
            "Sintesis tematik",
            "Keterbatasan tinjauan",
            "Pelaporan mengikuti PRISMA (ringkas)",
        ],
    ),
];

pub fn instantiate(conn: &Connection, template_key: &str) -> rusqlite::Result<i64> {
    let Some((_, name, items)) = TEMPLATES.iter().find(|(k, _, _)| *k == template_key) else {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    };
    conn.execute(
        "INSERT INTO checklists(template_key, name, created_at) VALUES(?1, ?2, ?3)",
        params![
            template_key,
            name,
            cendekia_sources::model::cendekia_time_now()
        ],
    )?;
    let cid = conn.last_insert_rowid();
    for (i, item) in items.iter().enumerate() {
        conn.execute(
            "INSERT INTO checklist_items(checklist_id, title, done, position) VALUES(?1, ?2, 0, ?3)",
            params![cid, item, i as i64],
        )?;
    }
    Ok(cid)
}

pub fn lists(conn: &Connection) -> Vec<(i64, String, i64, i64)> {
    conn.prepare(
        "SELECT c.id, c.name, COUNT(i.id), COALESCE(SUM(i.done),0) FROM checklists c LEFT JOIN checklist_items i ON i.checklist_id = c.id GROUP BY c.id ORDER BY c.id DESC",
    )
    .map(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map(|rows| rows.flatten().collect()).unwrap_or_default())
    .unwrap_or_default()
}

pub fn items(conn: &Connection, checklist_id: i64) -> Vec<(i64, String, bool)> {
    conn.prepare(
        "SELECT id, title, done FROM checklist_items WHERE checklist_id = ?1 ORDER BY position",
    )
    .map(|mut s| {
        s.query_map(params![checklist_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    })
    .unwrap_or_default()
}

pub fn set_done(conn: &Connection, item_id: i64, done: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE checklist_items SET done = ?1 WHERE id = ?2",
        params![done as i64, item_id],
    )?;
    Ok(())
}

pub fn progress(conn: &Connection, checklist_id: i64) -> f64 {
    let (total, done): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(done),0) FROM checklist_items WHERE checklist_id = ?1",
            params![checklist_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap_or((0, 0));
    if total == 0 {
        0.0
    } else {
        done as f64 / total as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instantiates_and_tracks_progress() {
        let c = cendekia_store::open_memory().unwrap();
        let id = instantiate(&c, "skripsi-kuantitatif").unwrap();
        assert_eq!(items(&c, id).len(), 11);
        let first = items(&c, id)[0].0;
        set_done(&c, first, true).unwrap();
        assert!((progress(&c, id) - 1.0 / 11.0).abs() < 1e-9);
        assert_eq!(lists(&c).len(), 1);
    }

    #[test]
    fn all_templates_instantiate() {
        let c = cendekia_store::open_memory().unwrap();
        for (key, _, _) in TEMPLATES {
            assert!(instantiate(&c, key).is_ok());
        }
    }
}
