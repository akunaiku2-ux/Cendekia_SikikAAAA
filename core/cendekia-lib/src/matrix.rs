//! F25 literature-review matrix: built-in + custom columns, cells editable, CSV/DOCX export.

use rusqlite::{params, Connection};

pub const BUILTIN_COLUMNS: &[(usize, &str)] = &[
    (0, "Tujuan"),
    (1, "Teori"),
    (2, "Metode"),
    (3, "Sampel"),
    (4, "Lokasi"),
    (5, "Temuan"),
    (6, "Keterbatasan"),
    (7, "Relevansi"),
];

pub fn create_project(conn: &Connection, name: &str) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO matrix_projects(name, created_at) VALUES(?1, ?2)",
        params![name, cendekia_sources::model::cendekia_time_now()],
    )?;
    let pid = conn.last_insert_rowid();
    for (pos, name) in BUILTIN_COLUMNS {
        conn.execute(
            "INSERT INTO matrix_columns(project_id, name, position, is_builtin) VALUES(?1, ?2, ?3, 1)",
            params![pid, name, *pos as i64],
        )?;
    }
    Ok(pid)
}

pub fn add_column(conn: &Connection, project_id: i64, name: &str) -> rusqlite::Result<i64> {
    let pos: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM matrix_columns WHERE project_id = ?1",
        params![project_id],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO matrix_columns(project_id, name, position, is_builtin) VALUES(?1, ?2, ?3, 0)",
        params![project_id, name, pos],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn columns(conn: &Connection, project_id: i64) -> Vec<(i64, String)> {
    conn.prepare("SELECT id, name FROM matrix_columns WHERE project_id = ?1 ORDER BY position")
        .map(|mut s| {
            s.query_map(params![project_id], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn add_row(conn: &Connection, project_id: i64, item_id: i64) -> rusqlite::Result<()> {
    for (col_id, _) in columns(conn, project_id) {
        conn.execute(
            "INSERT INTO matrix_cells(project_id, item_id, column_id, content, updated_at) VALUES(?1,?2,?3,'',?4)
             ON CONFLICT(project_id, item_id, column_id) DO NOTHING",
            params![project_id, item_id, col_id, cendekia_sources::model::cendekia_time_now()],
        )?;
    }
    Ok(())
}

pub fn set_cell(
    conn: &Connection,
    project_id: i64,
    item_id: i64,
    column_id: i64,
    content: &str,
    ai_generated: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO matrix_cells(project_id, item_id, column_id, content, ai_generated, updated_at) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(project_id, item_id, column_id) DO UPDATE SET content = excluded.content, ai_generated = excluded.ai_generated, updated_at = excluded.updated_at",
        params![project_id, item_id, column_id, content, ai_generated as i64, cendekia_sources::model::cendekia_time_now()],
    )?;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MatrixTable {
    pub columns: Vec<(i64, String)>,
    pub rows: Vec<MatrixRow>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MatrixRow {
    pub item_id: i64,
    pub title: String,
    pub cells: Vec<String>,
    pub ai_flags: Vec<bool>,
}

pub fn table(conn: &Connection, project_id: i64) -> MatrixTable {
    let cols = columns(conn, project_id);
    let mut rows = Vec::new();
    let item_ids: Vec<i64> = conn
        .prepare("SELECT DISTINCT item_id FROM matrix_cells WHERE project_id = ?1")
        .map(|mut s| {
            s.query_map(params![project_id], |r| r.get(0))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    for item_id in item_ids {
        let title: String = conn
            .query_row("SELECT r.title FROM library_items li JOIN records r ON r.id_internal = li.record_id WHERE li.id = ?1", params![item_id], |r| r.get(0))
            .unwrap_or_default();
        let mut cells = Vec::new();
        let mut ai_flags = Vec::new();
        for (col_id, _) in &cols {
            let (content, ai): (String, i64) = conn
                .query_row(
                    "SELECT content, ai_generated FROM matrix_cells WHERE project_id = ?1 AND item_id = ?2 AND column_id = ?3",
                    params![project_id, item_id, col_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or_default();
            cells.push(content);
            ai_flags.push(ai != 0);
        }
        rows.push(MatrixRow {
            item_id,
            title,
            cells,
            ai_flags,
        });
    }
    MatrixTable {
        columns: cols,
        rows,
    }
}

pub fn export_csv(conn: &Connection, project_id: i64) -> String {
    let t = table(conn, project_id);
    let mut out = String::from("Item");
    for (_, name) in &t.columns {
        out.push_str(&format!(",\"{}\"", name.replace('"', "\"\"")));
    }
    out.push('\n');
    for row in &t.rows {
        out.push_str(&format!("\"{}\"", row.title.replace('"', "\"\"")));
        for c in &row.cells {
            out.push_str(&format!(",\"{}\"", c.replace('"', "\"\"")));
        }
        out.push('\n');
    }
    out
}

pub fn export_docx(conn: &Connection, project_id: i64) -> Vec<u8> {
    let t = table(conn, project_id);
    let mut body = String::from(r#"<w:p><w:r><w:t>Matriks Tinjauan Pustaka</w:t></w:r></w:p>"#);
    for row in &t.rows {
        body.push_str("<w:p><w:r><w:t xml:space=\"preserve\">");
        body.push_str(&crate::export::xml_escape(&row.title));
        for (i, c) in row.cells.iter().enumerate() {
            if i < t.columns.len() {
                let col = crate::export::xml_escape(&t.columns[i].1);
                let val = crate::export::xml_escape(c);
                body.push_str(&format!(" | {col}: {val}"));
            }
        }
        body.push_str("</w:t></w:r></w:p>");
    }
    cendekia_cite::docx::build_docx(&body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::{Kind, Record};

    fn setup() -> (Connection, i64, i64) {
        let c = cendekia_store::open_memory().unwrap();
        let mut r = Record::new("x", Kind::Article, "Studi Kemiskinan");
        r.compute_id();
        let item = crate::library::add(&c, &r).unwrap();
        let pid = create_project(&c, "Skripsi Bab 2").unwrap();
        add_row(&c, pid, item).unwrap();
        (c, pid, item)
    }

    #[test]
    fn builtin_columns_and_cell_edits() {
        let (c, pid, item) = setup();
        let cols = columns(&c, pid);
        assert_eq!(cols.len(), 8);
        set_cell(&c, pid, item, cols[2].0, "survei", false).unwrap();
        let t = table(&c, pid);
        assert_eq!(t.rows[0].cells[2], "survei");
    }

    #[test]
    fn custom_column_and_exports() {
        let (c, pid, item) = setup();
        let custom = add_column(&c, pid, "Kebaruan").unwrap();
        set_cell(&c, pid, item, custom, "baru", true).unwrap();
        let csv = export_csv(&c, pid);
        assert!(csv.contains("Kebaruan"));
        assert!(csv.contains("baru"));
        let custom2 = add_column(&c, pid, "R&D <Note>").unwrap();
        set_cell(&c, pid, item, custom2, "p < 0.05 & valid", false).unwrap();
        let docx = export_docx(&c, pid);
        assert_eq!(&docx[..2], b"PK");
        let cur = std::io::Cursor::new(&docx);
        let mut zip = zip::ZipArchive::new(cur).unwrap();
        let mut doc = String::new();
        let mut entry = zip.by_name("word/document.xml").unwrap();
        std::io::Read::read_to_string(&mut entry, &mut doc).unwrap();
        assert!(doc.contains("R&amp;D &lt;Note&gt;"));
        assert!(doc.contains("p &lt; 0.05 &amp; valid"));
    }
}
