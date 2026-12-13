//! F38 flashcards with SM-2 spaced repetition and Anki-compatible CSV export.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

pub const DAY_SECS: i64 = 86_400;

#[derive(Debug, Clone, PartialEq)]
pub struct Sm2Result {
    pub interval_days: f64,
    pub ease: f64,
    pub reps: i64,
    pub lapses: i64,
    pub due_in_days: f64,
}

/// Classic SM-2: grade 0..5. <3 resets interval (lapse), >=3 schedules with ease.
pub fn sm2(grade: i64, interval_days: f64, ease: f64, reps: i64, lapses: i64) -> Sm2Result {
    let grade = grade.clamp(0, 5);
    let (mut ease_new, mut reps_new, mut lapses_new) = (ease, reps, lapses);
    let interval = if grade < 3 {
        lapses_new += 1;
        reps_new = 0;
        1.0
    } else {
        reps_new += 1;
        if reps_new == 1 {
            1.0
        } else if reps_new == 2 {
            6.0
        } else {
            (interval_days * ease).max(1.0)
        }
    };
    ease_new += 0.1 - (5.0 - grade as f64) * (0.08 + (5.0 - grade as f64) * 0.02);
    ease_new = ease_new.clamp(1.3, 2.8);
    Sm2Result {
        interval_days: interval,
        ease: ease_new,
        reps: reps_new,
        lapses: lapses_new,
        due_in_days: interval,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: i64,
    pub deck: String,
    pub front: String,
    pub back: String,
    pub due_at: i64,
    pub interval_days: f64,
    pub ease: f64,
    pub reps: i64,
}

pub fn add(
    conn: &Connection,
    deck: &str,
    front: &str,
    back: &str,
    item_id: Option<i64>,
    highlight_id: Option<i64>,
) -> rusqlite::Result<i64> {
    let now = cendekia_sources::model::cendekia_time_now();
    conn.execute(
        "INSERT INTO flashcards(deck, front, back, item_id, highlight_id, due_at, created_at) VALUES(?1,?2,?3,?4,?5,?6,?6)",
        params![deck, front, back, item_id, highlight_id, now],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn due(conn: &Connection, deck: Option<&str>, limit: usize) -> Vec<Card> {
    let now = cendekia_sources::model::cendekia_time_now();
    let sql = match deck {
        Some(_) => "SELECT id, deck, front, back, due_at, interval_days, ease, reps FROM flashcards WHERE due_at <= ?1 AND deck = ?2 ORDER BY due_at LIMIT ?3",
        None => "SELECT id, deck, front, back, due_at, interval_days, ease, reps FROM flashcards WHERE due_at <= ?1 ORDER BY due_at LIMIT ?3",
    };
    let mut stmt = match conn.prepare(sql) {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    let rows = if let Some(d) = deck {
        stmt.query_map(params![now, d, limit as i64], row_card)
    } else {
        stmt.query_map(params![now, "", limit as i64], row_card)
    };
    rows.map(|r| r.flatten().collect()).unwrap_or_default()
}

fn row_card(r: &rusqlite::Row<'_>) -> rusqlite::Result<Card> {
    Ok(Card {
        id: r.get(0)?,
        deck: r.get(1)?,
        front: r.get(2)?,
        back: r.get(3)?,
        due_at: r.get(4)?,
        interval_days: r.get(5)?,
        ease: r.get(6)?,
        reps: r.get(7)?,
    })
}

pub fn review(conn: &Connection, card_id: i64, grade: i64) -> rusqlite::Result<Sm2Result> {
    let (interval, ease, reps, lapses): (f64, f64, i64, i64) = conn.query_row(
        "SELECT interval_days, ease, reps, lapses FROM flashcards WHERE id = ?1",
        params![card_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let res = sm2(grade, interval, ease, reps, lapses);
    let now = cendekia_sources::model::cendekia_time_now();
    let due_at = now + (res.interval_days * DAY_SECS as f64) as i64;
    conn.execute(
        "UPDATE flashcards SET interval_days = ?1, ease = ?2, reps = ?3, lapses = ?4, due_at = ?5 WHERE id = ?6",
        params![res.interval_days, res.ease, res.reps, res.lapses, due_at, card_id],
    )?;
    conn.execute(
        "INSERT INTO card_reviews(card_id, reviewed_at, grade, interval_days) VALUES(?1, ?2, ?3, ?4)",
        params![card_id, now, grade, res.interval_days],
    )?;
    Ok(res)
}

pub fn decks(conn: &Connection) -> Vec<(String, i64, i64)> {
    conn.prepare("SELECT deck, COUNT(*), SUM(CASE WHEN due_at <= ?1 THEN 1 ELSE 0 END) FROM flashcards GROUP BY deck")
        .map(|mut s| s.query_map(params![cendekia_sources::model::cendekia_time_now()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|rows| rows.flatten().collect()).unwrap_or_default())
        .unwrap_or_default()
}

pub fn stats(conn: &Connection) -> (i64, i64, f64) {
    let total: i64 = conn
        .query_row("SELECT COUNT(*) FROM flashcards", [], |r| r.get(0))
        .unwrap_or(0);
    let reviews: i64 = conn
        .query_row("SELECT COUNT(*) FROM card_reviews", [], |r| r.get(0))
        .unwrap_or(0);
    let avg_grade: f64 = conn
        .query_row(
            "SELECT COALESCE(AVG(grade), 0) FROM card_reviews",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    (total, reviews, avg_grade)
}

/// Anki-compatible CSV: front,back,tags (one deck = one tag).
pub fn export_csv(conn: &Connection) -> String {
    let mut out = String::from("front,back,tags\n");
    if let Ok(mut stmt) = conn.prepare("SELECT front, back, deck FROM flashcards ORDER BY id") {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        }) {
            for (f, b, d) in rows.flatten() {
                out.push_str(&format!(
                    "\"{}\",\"{}\",\"{}\"\n",
                    f.replace('"', "\"\""),
                    b.replace('"', "\"\""),
                    d.replace('"', "\"\"")
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sm2_reference_progression() {
        // Grade 4 sequence: 1, 6, then interval*ease
        let r1 = sm2(4, 0.0, 2.5, 0, 0);
        assert_eq!(r1.interval_days, 1.0);
        let r2 = sm2(4, r1.interval_days, r1.ease, 1, 0);
        assert_eq!(r2.interval_days, 6.0);
        let r3 = sm2(4, r2.interval_days, r2.ease, 2, 0);
        assert!(r3.interval_days > 6.0);
    }

    #[test]
    fn failure_resets_and_lapses() {
        let r = sm2(1, 30.0, 2.5, 5, 0);
        assert_eq!(r.interval_days, 1.0);
        assert_eq!(r.reps, 0);
        assert_eq!(r.lapses, 1);
        assert!(r.ease < 2.5);
    }

    #[test]
    fn ease_never_below_floor() {
        let mut ease = 2.5;
        for _ in 0..20 {
            ease = sm2(0, 1.0, ease, 0, 0).ease;
        }
        assert!(ease >= 1.3);
    }
}
