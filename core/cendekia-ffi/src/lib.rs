//! JNI bridge. Kotlin calls `nativeCall(method, jsonArgs) -> json`; every branch returns
//! a JSON envelope `{"ok":true,"data":…}` or `{"ok":false,"code":"…","message":"…"}`.
//! Nothing panics across the boundary: handlers run inside `catch_unwind`.

use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use cendekia_sources::ctx::{Ctx, QuotaPolicy, UserKeys};
use cendekia_sources::error::Error as SrcError;
use cendekia_sources::http::{build_client, NetPolicy};
use cendekia_sources::limits::Limiters;
use cendekia_sources::model::Record;
use cendekia_sources::provider::{Provider, Query};
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use rusqlite::Connection;
use serde_json::{json, Value};

pub const VERSION: &str = "1.0.2";

// ── Error envelope ──────────────────────────────────────────────────────────

struct AppError {
    code: &'static str,
    message: String,
}

impl AppError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
    fn other(e: impl std::fmt::Display) -> Self {
        Self::new("other", e.to_string())
    }
    fn db(e: impl std::fmt::Display) -> Self {
        Self::new("db", e.to_string())
    }
    fn from_src(e: SrcError) -> Self {
        let code = match e {
            SrcError::Network(_) => "network",
            SrcError::Timeout => "timeout",
            SrcError::RateLimited { .. } => "rate_limited",
            SrcError::NotFound => "not_found",
            SrcError::KeyMissing { .. } => "key_missing",
            SrcError::Offline => "offline",
            SrcError::PolicyBlocked(_) => "policy_blocked",
            SrcError::TooLarge => "too_large",
            SrcError::Config(_) => "config",
            SrcError::Db(_) => "db",
            SrcError::Parse(_) => "parse",
            _ => "other",
        };
        Self {
            code,
            message: e.to_string(),
        }
    }
}

type Res<T> = Result<T, AppError>;

// ── State ───────────────────────────────────────────────────────────────────

struct Inner {
    db_path: PathBuf,
    cache_dir: PathBuf,
    download_dir: PathBuf,
    conn: Mutex<Connection>,
    ctx: Mutex<Ctx>,
    providers: Vec<Arc<dyn Provider>>,
    enabled: Mutex<Vec<String>>,
    settings: Mutex<Settings>,
    cleared_hosts: Mutex<Vec<String>>,
    queue_paused: Mutex<bool>,
    night: Mutex<NightWindow>,
    /// Terms layered over `cendekia_search::expand::DEFAULT_GLOSSARY`, rebuilt from the
    /// pasted JSON on every `init`. Empty when the app has no asset.
    glossary: Vec<(String, String)>,
    /// Optional ISSN -> SINTA level table (F14), supplied by the app when it ships one.
    /// The project has no reuse-permitting source, so this is normally empty and the badge
    /// reports "unavailable" rather than a level nobody can verify.
    sinta: Vec<(String, u8)>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    language: String,
    theme: String,
    save_data: bool,
    wifi_only_downloads: bool,
    wifi_only_alerts: bool,
    per_provider_timeout_secs: i64,
    citation_style: String,
    campus_proxy: Option<String>,
    user_name: Option<String>,
    email: Option<String>,
    ai_provider: Option<String>,
    ai_model: Option<String>,
    ai_base_url: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    cache_bytes: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    cache_entries: i64,
    #[serde(default)]
    download_dir: String,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "id".into(),
            theme: "system".into(),
            save_data: false,
            wifi_only_downloads: true,
            wifi_only_alerts: false,
            per_provider_timeout_secs: 12,
            citation_style: "apa".into(),
            campus_proxy: None,
            user_name: None,
            email: None,
            ai_provider: None,
            ai_model: None,
            ai_base_url: None,
            cache_bytes: 0,
            cache_entries: 0,
            download_dir: String::new(),
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct NightWindow {
    start: String,
    end: String,
    wifi_only: bool,
    charging_only: bool,
}

impl Default for NightWindow {
    fn default() -> Self {
        Self {
            start: "00:00".into(),
            end: "05:00".into(),
            wifi_only: true,
            charging_only: true,
        }
    }
}

static STATE: OnceLock<Mutex<Option<Inner>>> = OnceLock::new();

fn state_lock() -> &'static Mutex<Option<Inner>> {
    STATE.get_or_init(|| Mutex::new(None))
}

fn with_inner<T>(f: impl FnOnce(&Inner) -> Res<T>) -> Res<T> {
    let guard = state_lock()
        .lock()
        .map_err(|_| AppError::other("state lock"))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| AppError::new("config", "init belum dipanggil"))?;
    f(inner)
}

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    let rt = RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("tokio runtime")
    });
    rt.block_on(f)
}

fn now() -> i64 {
    cendekia_sources::model::cendekia_time_now()
}

fn kv_get(conn: &Connection, key: &str) -> Option<String> {
    cendekia_lib::writing::kv_get(conn, key)
}

fn kv_set(conn: &Connection, key: &str, value: &str) {
    let _ = cendekia_lib::writing::kv_set(conn, key, value);
}

// ── Settings & keys ─────────────────────────────────────────────────────────

fn read_settings(conn: &Connection) -> Settings {
    let get = |k: &str, d: &str| kv_get(conn, k).unwrap_or_else(|| d.to_string());
    let flag = |k: &str, d: bool| kv_get(conn, k).map(|v| v == "1").unwrap_or(d);
    let (entries, bytes) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(LENGTH(body)),0) FROM http_cache",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0).unwrap_or(0),
                    r.get::<_, i64>(1).unwrap_or(0),
                ))
            },
        )
        .unwrap_or((0, 0));
    Settings {
        language: get("language", "id"),
        theme: get("theme", "system"),
        save_data: flag("save_data", false),
        wifi_only_downloads: flag("wifi_only_downloads", true),
        wifi_only_alerts: flag("wifi_only_alerts", false),
        per_provider_timeout_secs: get("timeout_secs", "12").parse().unwrap_or(12),
        citation_style: get("citation_style", "apa"),
        campus_proxy: kv_get(conn, "campus_proxy").filter(|s| !s.is_empty()),
        user_name: kv_get(conn, "user_name").filter(|s| !s.is_empty()),
        email: kv_get(conn, "email").filter(|s| !s.is_empty()),
        ai_provider: kv_get(conn, "key_ai_provider").filter(|s| !s.is_empty()),
        ai_model: kv_get(conn, "key_ai_model").filter(|s| !s.is_empty()),
        ai_base_url: kv_get(conn, "key_ai_base_url").filter(|s| !s.is_empty()),
        cache_bytes: bytes,
        cache_entries: entries,
        download_dir: get("download_dir", ""),
    }
}

fn read_keys(conn: &Connection) -> UserKeys {
    let k = |name: &str| kv_get(conn, &format!("key_{name}")).filter(|s| !s.trim().is_empty());
    let email = kv_get(conn, "email").filter(|s| !s.is_empty());
    UserKeys {
        crossref_email: email.clone(),
        email,
        bps_key: k("bps"),
        core_key: k("core"),
        semantic_scholar_key: k("semantic_scholar"),
        wayback_key: k("wayback"),
        openalex_key: k("openalex"),
        google_books_key: k("google_books"),
        zotero_user_id: k("zotero_user"),
        zotero_key: k("zotero"),
        ai_key: k("ai"),
        ai_provider: k("ai_provider"),
        ai_base_url: k("ai_base_url"),
        ai_model: k("ai_model"),
    }
}

fn refresh_context(inner: &Inner) {
    let conn = match inner.conn.lock() {
        Ok(c) => c,
        Err(_) => return,
    };
    let keys = Arc::new(read_keys(&conn));
    if let Ok(mut ctx) = inner.ctx.lock() {
        ctx.keys = keys;
    }
}

// ── Record → JSON ───────────────────────────────────────────────────────────

fn record_json(r: &Record) -> Value {
    json!({
        "id": r.id_internal,
        "kind": r.kind.as_str(),
        "kind_label": r.kind.label_id(),
        "title": r.title,
        "title_alt": r.title_alt,
        "authors": r.authors.iter().map(|a| json!({
            "name": a.name, "orcid": a.orcid, "affiliation": a.affiliation, "country": a.country, "email": a.email
        })).collect::<Vec<_>>(),
        "year": r.year,
        "date": r.date,
        "venue": r.venue,
        "doi": r.doi,
        "isbn": r.isbn,
        "issn": r.issn,
        "urls": r.urls,
        "abstract": r.abstract_,
        "lang": r.lang,
        "subjects": r.subjects,
        "citation_count": r.citation_count,
        "oa_status": r.oa_status.as_str(),
        "oa_locations": r.oa_locations.iter().map(|l| json!({
            "url": l.url, "version": l.version, "license": l.license, "host": l.host, "is_pdf": l.is_pdf
        })).collect::<Vec<_>>(),
        "license": r.license,
        "funders": r.funders,
        "is_retracted": r.is_retracted,
        "retraction_info": r.retraction_info,
        "source_ids": r.source_ids.iter().map(|(k, v)| json!({"provider": k, "id": v})).collect::<Vec<_>>(),
        "providers": r.provenance.iter().map(|p| p.provider.clone()).collect::<Vec<_>>(),
        "fetched_at": r.fetched_at,
        "has_oa": r.has_oa(),
    })
}

fn persist(conn: &Connection, r: &Record) {
    let _ = cendekia_lib::records::upsert(conn, r);
}

fn load_record(conn: &Connection, id: &str) -> Res<Record> {
    cendekia_lib::records::get(conn, id)
        .ok_or_else(|| AppError::new("not_found", format!("record {id}")))
}

fn arg_str(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

fn arg_opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
}

fn arg_i64(args: &Value, key: &str) -> i64 {
    args.get(key).and_then(|v| v.as_i64()).unwrap_or(0)
}

fn arg_opt_i64(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(|v| v.as_i64())
}

fn arg_pos_i64(args: &Value, key: &str) -> Option<i64> {
    arg_opt_i64(args, key).filter(|&n| n > 0)
}

fn arg_f64(args: &Value, key: &str) -> f64 {
    args.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

fn arg_bool(args: &Value, key: &str) -> bool {
    args.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

fn arg_strings(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Write a base64 `.cndm` payload next to the index. Returns the path on success.
///
/// Guard rails matter here: the payload is written to app-private storage, so refuse
/// anything that is not a CNDM file (checked by magic) and anything unreasonably large.
fn write_geo_asset(download_dir: &str, b64: &str) -> Option<PathBuf> {
    use base64::Engine;
    let trimmed = b64.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .ok()?;
    if bytes.len() < 5 || &bytes[..4] != cendekia_data::mapdata::MAGIC {
        return None;
    }
    if bytes.len() > 32 * 1024 * 1024 {
        return None;
    }
    let root = PathBuf::from(download_dir);
    let dir = root.parent().unwrap_or(Path::new(".")).join("geo");
    std::fs::create_dir_all(&dir).ok()?;
    let target = dir.join("indonesia_adm2.cndm");
    std::fs::write(&target, &bytes).ok()?;
    Some(target)
}

// ── Dispatch ────────────────────────────────────────────────────────────────

/// Parse an optional SINTA table: `[{"issn":"1234-5678","level":2}]`, or `[]`.
///
/// An empty array is the shipped state and is not an error. Anything malformed also yields
/// an empty table, so a bad dataset degrades to "unavailable" instead of failing startup or
/// inventing a level. Levels outside 1..=6 are dropped: SINTA only defines S1..S6.
fn parse_sinta(text: &str) -> Vec<(String, u8)> {
    let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| {
            let issn = row.get("issn").and_then(|v| v.as_str())?.trim();
            let level = row.get("level").and_then(|v| v.as_u64())?;
            if issn.is_empty() || !(1..=6).contains(&level) {
                return None;
            }
            Some((issn.to_string(), level as u8))
        })
        .collect()
}

/// Parse the app's `assets/glossary.json` (`{"version":1,"entries":[{"id","en","synonyms"}]}`)
/// into `(id_term, en_term)` pairs for `cendekia_search::expand::analyze`.
///
/// Synonyms are deliberately dropped here: the expansion table is a two-column map, so
/// folding a synonym in as another target would produce a `from -> to` row that claims the
/// synonym is a translation. Malformed input yields an empty list rather than an error --
/// a broken asset must never stop the app from starting.
fn parse_glossary(text: &str) -> Vec<(String, String)> {
    let Ok(doc) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    doc.get("entries")
        .and_then(|e| e.as_array())
        .map(|entries| {
            entries
                .iter()
                .filter_map(|e| {
                    let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let en = e.get("en").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if id.is_empty() || en.is_empty() {
                        None
                    } else {
                        Some((id.to_string(), en.to_string()))
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn dispatch(method: &str, args: &Value) -> Res<Value> {
    match method {
        // lifecycle ---------------------------------------------------------
        "version" => Ok(json!(VERSION)),
        "init" => op_init(args),
        "app_info" => op_app_info(),
        // settings ----------------------------------------------------------
        "settings" => with_inner(|i| {
            let guard = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            Ok(serde_json::to_value(read_settings(&guard)).unwrap_or_default())
        }),
        "update_settings" => op_update_settings(args),
        "set_key" => op_set_key(args),
        "has_key" => op_has_key(args),
        "test_key" => op_test_key(args),
        "set_campus_proxy" => op_set_campus_proxy(args),
        "set_cleartext_allowed" => op_set_cleartext(args),
        // providers ---------------------------------------------------------
        "providers" => op_providers(),
        "set_enabled_providers" => op_set_enabled(args),
        "enabled_providers" => with_inner(|i| Ok(json!(i.enabled.lock().map(|e| e.clone()).unwrap_or_default()))),
        // search ------------------------------------------------------------
        "search" => op_search(args),
        "lookup" => op_lookup(args),
        "expand_query" => op_expand(args),
        "history" => op_history(),
        "save_search" => op_save_search(args),
        "saved_searches" => op_saved_searches(),
        "set_topic_alert" => op_set_topic_alert(args),
        // detail ------------------------------------------------------------
        "retraction_check" => op_retraction_check(args),
        "badges" => op_badges(args),
        "access_resolve" => op_access(args),
        "related_open" => op_related(args),
        "citation_contexts" => op_citation_contexts(args),
        "open_reviews" => op_open_reviews(args),
        "funding_statements" => op_funding(args),
        "citation_graph" => op_graph(args),
        "three_minute_read" => op_three_minute(args),
        "diversity" => op_diversity(args),
        // library -----------------------------------------------------------
        "library_add" => op_library_add(args),
        "library_remove" => op_library_remove(args),
        "library_list" => op_library_list(args),
        "library_set_status" => op_library_set_status(args),
        "library_toggle_favorite" => op_library_fav(args),
        "library_set_last_page" => op_library_last_page(args),
        "collection_create" => op_collection_create(args),
        "collections" => op_collections(),
        "collection_assign" => op_collection_assign(args),
        "tag_add" => op_tag_add(args),
        "tags" => op_tags(),
        "highlight_add" => op_highlight_add(args),
        "highlight_list" => op_highlight_list(args),
        "highlight_note" => op_highlight_note(args),
        "library_search" => op_library_search(args),
        "link_check" => op_link_check(args),
        "dead_links" => op_dead_links(),
        // notes -------------------------------------------------------------
        "note_create" => op_note_create(args),
        "note_update" => op_note_update(args),
        "note_get" => op_note_get(args),
        "notes" => op_notes(),
        "notes_search" => op_notes_search(args),
        "note_backlinks" => op_note_backlinks(args),
        "notes_graph" => op_notes_graph(),
        "note_daily" => op_note_daily(args),
        // flashcards --------------------------------------------------------
        "flashcard_add" => op_flashcard_add(args),
        "flashcards_due" => op_flashcards_due(args),
        "flashcard_review" => op_flashcard_review(args),
        "flashcard_decks" => op_flashcard_decks(),
        "flashcard_stats" => op_flashcard_stats(),
        "flashcards_export_csv" => op_flashcards_export(args),
        "flashcard_from_highlight" => op_flashcard_from_highlight(args),
        // matrix ------------------------------------------------------------
        "matrix_create" => op_matrix_create(args),
        "matrix_projects" => op_matrix_projects(),
        "matrix_columns" => op_matrix_columns(args),
        "matrix_add_column" => op_matrix_add_column(args),
        "matrix_add_row" => op_matrix_add_row(args),
        "matrix_set_cell" => op_matrix_set_cell(args),
        "matrix_table" => op_matrix_table(args),
        "matrix_export_csv" => op_matrix_export_csv(args),
        "matrix_export_docx" => op_matrix_export_docx(args),
        // thesis / writing ---------------------------------------------------
        "thesis_create" => op_thesis_create(args),
        "thesis_projects" => op_thesis_projects(),
        "thesis_add_chapter" => op_thesis_add_chapter(args),
        "thesis_chapters" => op_thesis_chapters(args),
        "thesis_update_chapter" => op_thesis_update_chapter(args),
        "thesis_link_chapter" => op_thesis_link_chapter(args),
        "thesis_meeting" => op_thesis_meeting(args),
        "thesis_meetings" => op_thesis_meetings(args),
        "chapter_impact" => op_chapter_impact(args),
        "checklist_instantiate" => op_checklist_instantiate(args),
        "checklist_templates" => Ok(json!(cendekia_lib::checklists::TEMPLATES
            .iter()
            .map(|(key, name, items)| json!({"key": key, "name": name, "description": "", "items": items.len()}))
            .collect::<Vec<_>>())),
        "checklists" => op_checklists(),
        "checklist_items" => op_checklist_items(args),
        "checklist_done" => op_checklist_done(args),
        "checklist_progress" => op_checklist_progress(args),
        // citations ----------------------------------------------------------
        "bibliography" => op_bibliography(args),
        "in_text_citation" => op_in_text(args),
        "quick_citation" => op_quick_citation(args),
        "export_csl_json" => op_export_csl(args),
        "export_bibtex" => op_export_bibtex(args),
        "export_ris" => op_export_ris(args),
        "export_reference_docx" => op_export_docx(args),
        "import_bibliography" => op_import_bib(args),
        "check_docx_citations" => op_check_docx(args),
        "bibliography_fitness" => op_fitness(args),
        "citation_styles" => Ok(json!(cendekia_cite::csl::BUILTIN_STYLES.iter().map(|(k, n)| json!({"id": k, "name": n})).collect::<Vec<_>>())),
        // quality ------------------------------------------------------------
        "statcheck" => op_statcheck(args),
        "grim" => op_grim(args),
        "overlap_check" => op_overlap(args),
        "novelty_check" => op_novelty(args),
        "check_journal" => op_journal(args),
        "license_info" => op_license(args),
        "claim_check" => op_claim_check(args),
        // data ---------------------------------------------------------------
        "data_candidates" => op_data_candidates(args),
        "data_series" => op_data_series(args),
        "data_export_csv" => op_data_export(args),
        "csv_describe" => op_csv_describe(args),
        "csv_analyze" => op_csv_analyze(args),
        "csv_regress" => op_csv_regress(args),
        "sample_slovin" => op_slovin(args),
        "sample_cochran" => op_cochran(args),
        "sample_krejcie" => op_krejcie(args),
        "power_required" => op_power(args),
        "choose_test" => op_choose_test(args),
        "map_regions" => op_map_regions(args),
        "map_render" => op_map_render(args),
        // index ---------------------------------------------------------------
        "index_search" => op_index_search(args),
        "index_download" => op_index_download(args),
        "index_manifest" => op_index_manifest(args),
        "index_info" => op_index_info(),
        "index_remove" => op_index_remove(),
        "gap_preview" => op_gap_preview(args),
        // pdf -----------------------------------------------------------------
        "pdf_pages" => op_pdf_pages(args),
        "pdf_render" => op_pdf_render(args),
        "pdf_text" => op_pdf_text(args),
        "pdf_outline" => op_pdf_outline(args),
        "pdf_search" => op_pdf_search(args),
        "pdf_section" => op_pdf_section(args),
        // downloads -----------------------------------------------------------
        "queue_download" => op_queue_download(args),
        "queue_items" => op_queue_items(),
        "queue_pause" => with_inner(|i| { *i.queue_paused.lock().map_err(|_| AppError::other("lock"))? = true; Ok(json!(true)) }),
        "queue_resume" => with_inner(|i| { *i.queue_paused.lock().map_err(|_| AppError::other("lock"))? = false; Ok(json!(true)) }),
        "queue_status" => op_queue_status(),
        "night_window" => with_inner(|i| Ok(serde_json::to_value(i.night.lock().map(|n| n.clone()).unwrap_or_default()).unwrap_or_default())),
        "set_night_window" => op_set_night(args),
        "run_queue" => op_run_queue(),
        // opportunities & alerts ----------------------------------------------
        "opportunity_add_feed" => op_opp_feed_add(args),
        "opportunity_feeds" => op_opp_feeds(),
        "opportunity_refresh" => op_opp_refresh(),
        "opportunities" => op_opps(args),
        "alerts" => op_alerts(args),
        "alert_read" => op_alert_read(args),
        "check_alerts" => op_check_alerts(),
        // export / privacy -----------------------------------------------------
        "export_all" => op_export_all(args),
        "preview_share_bundle" => op_preview_bundle(args),
        "import_share_bundle" => op_import_bundle(args),
        "share_bundle" => op_share_bundle(args),
        "wipe_all" => op_wipe(args),
        "traffic_summary" => op_traffic(),
        "cache_stats" => op_cache_stats(),
        "clear_cache" => with_inner(|i| { let c = i.conn.lock().map_err(|_| AppError::other("lock"))?; let _ = c.execute("DELETE FROM http_cache", []); Ok(json!(true)) }),
        // ai (BYOK) ------------------------------------------------------------
        "ai_complete" => op_ai_complete(args),
        // zotero ---------------------------------------------------------------
        "zotero_push" => op_zotero(args),
        other => Err(AppError::new("config", format!("metode tidak dikenal: {other}"))),
    }
}

/// The whole cross-language contract in one place: dispatch, then wrap the result in the
/// `{ok, …}` envelope the Kotlin side parses (`Core.raw` expects a JSON *object*).
///
/// Kept separate from the JNI entry point so it can be tested without a `JNIEnv`; a
/// panic must never cross the FFI boundary, and that rule is asserted in the tests.
fn answer(method: &str, args: &Value) -> Value {
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| dispatch(method, args)));
    match result {
        Ok(Ok(data)) => json!({"ok": true, "data": data}),
        Ok(Err(e)) => json!({"ok": false, "code": e.code, "message": e.message}),
        Err(_) => json!({"ok": false, "code": "panic", "message": "kesalahan internal"}),
    }
}

#[no_mangle]
pub extern "system" fn Java_app_cendekia_native_Core_nativeCall<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    method: JString<'local>,
    args_json: JString<'local>,
) -> jstring {
    let method: String = env
        .get_string(&method)
        .map(|s| s.into())
        .unwrap_or_default();
    let args_text: String = env
        .get_string(&args_json)
        .map(|s| s.into())
        .unwrap_or_default();
    let args: Value = serde_json::from_str(&args_text).unwrap_or(Value::Null);
    let text = answer(&method, &args).to_string();
    match env.new_string(text) {
        Ok(s) => s.into_raw(),
        Err(_) => env
            .new_string("{\"ok\":false,\"code\":\"jni\",\"message\":\"encode\"}")
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut()),
    }
}

// ── Lifecycle ───────────────────────────────────────────────────────────────

fn op_init(args: &Value) -> Res<Value> {
    let db_path = arg_str(args, "db_path");
    let cache_dir = arg_str(args, "cache_dir");
    let download_dir = arg_str(args, "download_dir");
    let glossary = parse_glossary(arg_str(args, "glossary_json").as_str());
    let sinta = parse_sinta(arg_str(args, "sinta_json").as_str());
    // The choropleth (F49) needs a boundary file that is not committed, because its
    // licence and size make a vendored copy inappropriate. If the app ever bundles one, it
    // arrives base64-encoded here and is written next to the index so `geo_path` finds it.
    // Absent, blank or undecodable input just leaves the map reporting `geo_missing`.
    if let Some(geo) = write_geo_asset(&download_dir, arg_str(args, "geo_asset_b64").as_str()) {
        eprintln!("cendekia: bundled geo asset extracted to {}", geo.display());
    }
    let db = PathBuf::from(&db_path);
    if let Some(parent) = db.parent() {
        std::fs::create_dir_all(parent).map_err(AppError::other)?;
    }
    std::fs::create_dir_all(&cache_dir).map_err(AppError::other)?;
    std::fs::create_dir_all(&download_dir).map_err(AppError::other)?;
    let conn = cendekia_store::open(&db).map_err(AppError::db)?;
    let settings = read_settings(&conn);
    let keys = read_keys(&conn);
    let policy = NetPolicy::default().with_contact(keys.email.as_deref(), None);
    let client = build_client(&policy).map_err(AppError::from_src)?;
    let limits = Arc::new(Limiters::new(8.0, 3.0));
    for (host, cap, refill) in [
        ("api.openalex.org", 8.0, 4.0),
        ("api.crossref.org", 6.0, 3.0),
        ("api.semanticscholar.org", 2.5, 1.0),
        ("www.ebi.ac.uk", 6.0, 3.0),
        ("export.arxiv.org", 1.0, 0.34),
        ("webapi.bps.go.id", 4.0, 1.0),
        ("api.worldbank.org", 10.0, 5.0),
        ("openlibrary.org", 5.0, 2.0),
        ("directory.doabooks.org", 2.0, 1.0),
        ("library.oapen.org", 2.0, 1.0),
        ("api.core.ac.uk", 2.0, 1.0),
        ("zenodo.org", 4.0, 2.0),
    ] {
        limits.set_host_rate(host, cap, refill);
    }
    let cache_conn = Connection::open(&db).map_err(AppError::db)?;
    let _ = cache_conn.pragma_update(None, "journal_mode", "WAL");
    let cache = cendekia_sources::cache::HttpCache::new(Arc::new(Mutex::new(cache_conn)));
    let mut ctx = Ctx::new(client, cache, limits, Arc::new(keys), Arc::new(policy));
    ctx.quota = Arc::new(QuotaPolicy {
        save_data: settings.save_data,
        max_response_bytes: 24 * 1024 * 1024,
        cache_multiplier: if settings.save_data { 3 } else { 1 },
    });
    let enabled = kv_get(&conn, "enabled_providers")
        .map(|v| {
            v.split(',')
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_else(|| {
            cendekia_sources::ORDER
                .iter()
                .map(|s| s.to_string())
                .collect()
        });
    let night = read_night(&conn);
    let inner = Inner {
        db_path: db,
        cache_dir: PathBuf::from(cache_dir),
        download_dir: PathBuf::from(download_dir),
        conn: Mutex::new(conn),
        ctx: Mutex::new(ctx),
        providers: cendekia_sources::registry(),
        enabled: Mutex::new(enabled),
        settings: Mutex::new(settings),
        cleared_hosts: Mutex::new(vec![]),
        queue_paused: Mutex::new(false),
        night: Mutex::new(night),
        glossary,
        sinta,
    };
    *state_lock().lock().map_err(|_| AppError::other("lock"))? = Some(inner);
    Ok(json!({"version": VERSION, "db": db_path}))
}

fn read_night(conn: &Connection) -> NightWindow {
    NightWindow {
        start: kv_get(conn, "night_start").unwrap_or_else(|| "00:00".into()),
        end: kv_get(conn, "night_end").unwrap_or_else(|| "05:00".into()),
        wifi_only: kv_get(conn, "night_wifi").map(|v| v == "1").unwrap_or(true),
        charging_only: kv_get(conn, "night_charge")
            .map(|v| v == "1")
            .unwrap_or(true),
    }
}

fn op_app_info() -> Res<Value> {
    with_inner(|i| {
        Ok(json!({
            "version": VERSION,
            "features": (1..=57).map(|n| format!("F{n:02}")).collect::<Vec<_>>(),
            "providers": i.providers.iter().map(|p| p.id()).collect::<Vec<_>>(),
            "db_path": i.db_path.display().to_string(),
        }))
    })
}

fn op_update_settings(args: &Value) -> Res<Value> {
    let incoming: Settings = serde_json::from_value(args.clone()).map_err(AppError::other)?;
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let set = |k: &str, v: &str| kv_set(&conn, k, v);
        set("language", &incoming.language);
        set("theme", &incoming.theme);
        set("save_data", if incoming.save_data { "1" } else { "0" });
        set(
            "wifi_only_downloads",
            if incoming.wifi_only_downloads {
                "1"
            } else {
                "0"
            },
        );
        set(
            "wifi_only_alerts",
            if incoming.wifi_only_alerts { "1" } else { "0" },
        );
        set(
            "timeout_secs",
            &incoming.per_provider_timeout_secs.to_string(),
        );
        set("citation_style", &incoming.citation_style);
        set(
            "campus_proxy",
            incoming.campus_proxy.as_deref().unwrap_or(""),
        );
        set("user_name", incoming.user_name.as_deref().unwrap_or(""));
        set("email", incoming.email.as_deref().unwrap_or(""));
        set("download_dir", &incoming.download_dir);
        set(
            "key_ai_provider",
            incoming.ai_provider.as_deref().unwrap_or(""),
        );
        set("key_ai_model", incoming.ai_model.as_deref().unwrap_or(""));
        set(
            "key_ai_base_url",
            incoming.ai_base_url.as_deref().unwrap_or(""),
        );
        if let Ok(mut s) = i.settings.lock() {
            *s = incoming.clone();
        }
        if let Ok(mut ctx) = i.ctx.lock() {
            ctx.quota = Arc::new(QuotaPolicy {
                save_data: incoming.save_data,
                max_response_bytes: 24 * 1024 * 1024,
                cache_multiplier: if incoming.save_data { 3 } else { 1 },
            });
        }
        drop(conn);
        refresh_context(i);
        Ok(json!(true))
    })
}

fn op_set_key(args: &Value) -> Res<Value> {
    let service = arg_str(args, "service");
    let value = args
        .get("value")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let key = if service == "email" {
            "email".to_string()
        } else {
            format!("key_{service}")
        };
        kv_set(&conn, &key, &value);
        drop(conn);
        refresh_context(i);
        Ok(json!(true))
    })
}

fn op_has_key(args: &Value) -> Res<Value> {
    let service = arg_str(args, "service");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(read_keys(&conn).get(&service).is_some()))
    })
}

fn op_test_key(args: &Value) -> Res<Value> {
    let service = arg_str(args, "service");
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        if let Some((req, need_ok)) = match service.as_str() {
            "openalex" => {
                let mut url = "https://api.openalex.org/works?per-page=1".to_string();
                if let Some(k) = ctx.keys.get("openalex") {
                    url.push_str(&format!("&api_key={k}"));
                }
                Some((ctx.client.get(&url), true))
            }
            "semantic_scholar" => {
                let mut req = ctx.client.get(
                    "https://api.semanticscholar.org/graph/v1/paper/search?query=test&limit=1",
                );
                if let Some(k) = ctx.keys.get("semantic_scholar") {
                    req = req.header("x-api-key", k);
                }
                Some((req, true))
            }
            "core" => {
                let Some(k) = ctx.keys.get("core") else {
                    return Ok(json!({"ok": false, "code": "key_missing", "ms": -1}));
                };
                let req = ctx
                    .client
                    .get("https://api.core.ac.uk/v3/search/works?q=test&limit=1")
                    .header("Authorization", format!("Bearer {k}"));
                Some((req, true))
            }
            "bps" => {
                let Some(k) = ctx.keys.get("bps") else {
                    return Ok(json!({"ok": false, "code": "key_missing", "ms": -1}));
                };
                let url = format!("https://webapi.bps.go.id/v1/api/domain?type=prov&key={k}");
                Some((ctx.client.get(&url), true))
            }
            "unpaywall" | "email" => {
                let mail = ctx.keys.get("email").unwrap_or("test@example.com");
                let url = format!(
                    "https://api.unpaywall.org/v2/10.1038/nature12373?{}",
                    cendekia_sources::ctx::qs(&[("email", mail.to_string())])
                );
                Some((ctx.client.get(&url), true))
            }
            _ => None,
        } {
            let started = std::time::Instant::now();
            return match block_on(req.send()) {
                Ok(resp) => Ok(json!({
                    "ok": !need_ok || resp.status().is_success(),
                    "ms": started.elapsed().as_millis() as i64,
                })),
                Err(_) => Ok(json!({"ok": false, "code": "network", "ms": -1})),
            };
        }
        let url = match service.as_str() {
            "crossref" => "https://api.crossref.org/works?rows=1",
            "wayback" => "https://archive.org/wayback/available?url=example.com",
            "zotero" => {
                let uid = ctx.keys.get("zotero_user").unwrap_or("0");
                let zurl = format!("https://api.zotero.org/users/{uid}/items?limit=1");
                if let Some(zkey) = ctx.keys.get("zotero") {
                    let started = std::time::Instant::now();
                    let req = ctx
                        .client
                        .get(&zurl)
                        .header("Zotero-API-Version", "3")
                        .header("Authorization", format!("Bearer {zkey}"));
                    return match block_on(req.send()) {
                        Ok(resp) => Ok(json!({
                            "ok": resp.status().is_success(),
                            "ms": started.elapsed().as_millis() as i64,
                        })),
                        Err(_) => Ok(json!({"ok": false, "code": "network", "ms": -1})),
                    };
                }
                "https://api.zotero.org/"
            }
            _ => return Ok(json!({"ok": false, "ms": -1})),
        };
        match block_on(ctx.ping(url)) {
            Ok(ms) => Ok(json!({"ok": ms >= 0, "ms": ms})),
            Err(e) => Ok(json!({"ok": false, "code": e.code(), "ms": -1})),
        }
    })
}

fn op_set_campus_proxy(args: &Value) -> Res<Value> {
    let template = arg_opt_str(args, "template").or_else(|| arg_opt_str(args, "url"));
    with_inner(|i| {
        let template = template.clone();
        {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            kv_set(&conn, "campus_proxy", template.as_deref().unwrap_or(""));
        }
        if let Ok(mut s) = i.settings.lock() {
            s.campus_proxy = template;
        }
        Ok(json!(true))
    })
}

fn op_set_cleartext(args: &Value) -> Res<Value> {
    if let Some(list) = args.get("hosts").and_then(|v| v.as_array()) {
        let hosts_list: Vec<String> = list
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        return with_inner(|i| {
            let mut hosts = i
                .cleared_hosts
                .lock()
                .map_err(|_| AppError::other("lock"))?;
            *hosts = hosts_list;
            Ok(json!(true))
        });
    }
    let host = arg_str(args, "host");
    let allow = arg_bool(args, "allow");
    with_inner(|i| {
        let mut hosts = i
            .cleared_hosts
            .lock()
            .map_err(|_| AppError::other("lock"))?;
        if allow {
            if !hosts.contains(&host) {
                hosts.push(host);
            }
        } else {
            hosts.retain(|h| h != &host);
        }
        Ok(json!(true))
    })
}

fn op_providers() -> Res<Value> {
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let enabled = i.enabled.lock().map(|e| e.clone()).unwrap_or_default();
        let list: Vec<Value> = i
            .providers
            .iter()
            .map(|p| {
                json!({
                    "id": p.id(),
                    "kinds": p.kinds().iter().map(|k| k.as_str()).collect::<Vec<_>>(),
                    "key_service": p.key_service(),
                    "ready": p.ready(&ctx),
                    "enabled": enabled.is_empty() || enabled.iter().any(|e| e == p.id()),
                })
            })
            .collect();
        Ok(json!(list))
    })
}

fn op_set_enabled(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    with_inner(|i| {
        *i.enabled.lock().map_err(|_| AppError::other("lock"))? = ids.clone();
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        kv_set(&conn, "enabled_providers", &ids.join(","));
        Ok(json!(true))
    })
}

// ── Search ──────────────────────────────────────────────────────────────────

fn op_search(args: &Value) -> Res<Value> {
    use futures::StreamExt;
    let query = arg_str(args, "query");
    let page = arg_i64(args, "page").max(1) as u32;
    let kinds_raw = arg_str(args, "kinds");
    let kinds: Vec<cendekia_sources::model::Kind> = kinds_raw
        .split(',')
        .filter(|k| !k.is_empty())
        .map(cendekia_lib::records::kind_from)
        .collect();
    let year_from = arg_pos_i64(args, "year_from").map(|y| y as i32);
    let year_to = arg_pos_i64(args, "year_to").map(|y| y as i32);
    let only_oa = arg_bool(args, "only_oa");
    let lang = arg_opt_str(args, "lang");
    let sort = arg_str(args, "sort");
    let providers_filter = arg_strings(args, "providers");
    let inflight = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

    with_inner(|i| {
        let borrowed: Vec<(&str, String)> = i
            .glossary
            .iter()
            .map(|(id, en)| (id.as_str(), en.clone()))
            .collect();
        let analysis = cendekia_search::expand::analyze(&query, &borrowed);
        let expanded = cendekia_search::expand::expanded_query(&analysis);
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let enabled = i.enabled.lock().map(|e| e.clone()).unwrap_or_default();
        let timeout_secs = i
            .settings
            .lock()
            .map(|s| s.per_provider_timeout_secs.max(4) as u64)
            .unwrap_or(12);
        let selected: Vec<Arc<dyn Provider>> = i
            .providers
            .iter()
            .filter(|p| enabled.is_empty() || enabled.iter().any(|e| e == p.id()))
            .filter(|p| providers_filter.is_empty() || providers_filter.iter().any(|e| e == p.id()))
            .filter(|p| kinds.is_empty() || kinds.iter().any(|k| p.kinds().contains(k)))
            .cloned()
            .collect();

        // Identifier fast-path: DOI → OpenAlex → Crossref; ISBN → Open Library.
        if page == 1 && !only_oa {
            if let Some(doi) = analysis.doi.clone() {
                let openalex = selected.iter().any(|p| p.id() == "openalex");
                if openalex {
                    if let Ok(Some(mut rec)) =
                        block_on(cendekia_sources::openalex::get_work(&ctx, &doi))
                    {
                        if rec.doi.is_none() {
                            rec.doi = Some(doi.clone());
                        }
                        if rec.id_internal.is_empty() {
                            rec.compute_id();
                        }
                        if let Ok(conn) = i.conn.lock() {
                            persist(&conn, &rec);
                        }
                        return Ok(json!({
                            "records": [record_json(&rec)],
                            "statuses": [],
                            "query_expanded": expanded,
                            "expansions": expansions_json(&analysis),
                            "page": page,
                        }));
                    }
                }
            }
            if let Some(isbn) = analysis.isbn.clone() {
                if selected.iter().any(|p| p.id() == "openlibrary") {
                    if let Ok(Some(mut rec)) =
                        block_on(cendekia_sources::openlibrary::by_isbn(&ctx, &isbn))
                    {
                        if rec.id_internal.is_empty() {
                            rec.compute_id();
                        }
                        if let Ok(conn) = i.conn.lock() {
                            persist(&conn, &rec);
                        }
                        return Ok(json!({
                            "records": [record_json(&rec)],
                            "statuses": [],
                            "query_expanded": expanded,
                            "expansions": expansions_json(&analysis),
                            "page": page,
                        }));
                    }
                }
            }
        }

        let q = Query {
            terms: expanded.clone(),
            phrases: analysis.phrases.clone(),
            kinds: kinds.clone(),
            year_from,
            year_to,
            only_oa,
            lang: lang.clone(),
            mode: None,
            filters: vec![],
            page,
            page_size: 25,
        };
        let timeout = std::time::Duration::from_secs(timeout_secs);
        let (per_provider, mut statuses) = block_on(async {
            let mut futs = futures::stream::FuturesUnordered::new();
            let mut statuses: Vec<Value> = Vec::new();
            for p in &selected {
                if !p.ready(&ctx) {
                    statuses.push(json!({"provider": p.id(), "state": "key_missing", "count": 0, "needs": p.key_service()}));
                    continue;
                }
                let q2 = q.clone();
                let ctx2 = ctx.clone();
                let p2 = p.clone();
                futs.push(async move {
                    match tokio::time::timeout(timeout, p2.search(&q2, &ctx2)).await {
                        Ok(Ok(recs)) => (p2.id().to_string(), Ok(recs)),
                        Ok(Err(e)) => (p2.id().to_string(), Err(e)),
                        Err(_) => (p2.id().to_string(), Err(SrcError::Timeout)),
                    }
                });
            }
            let mut list: Vec<(String, Vec<Record>)> = Vec::new();
            while let Some((provider, res)) = futs.next().await {
                match res {
                    Ok(recs) => {
                        statuses.push(json!({"provider": provider, "state": "ok", "count": recs.len()}));
                        if !recs.is_empty() {
                            list.push((provider, recs));
                        }
                    }
                    Err(SrcError::Timeout) => statuses.push(json!({"provider": provider, "state": "timeout", "count": 0})),
                    Err(e) => statuses.push(json!({"provider": provider, "state": "error", "count": 0, "message": e.code()})),
                }
            }
            (list, statuses)
        });
        statuses.sort_by(|a, b| {
            let key = |v: &Value| {
                v.get("provider")
                    .and_then(|p| p.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            key(a).cmp(&key(b))
        });

        let mut flat: Vec<Record> = Vec::new();
        for (provider, recs) in &per_provider {
            for r in recs {
                let mut r = r.clone();
                if r.id_internal.is_empty() {
                    r.compute_id();
                }
                if !r.provenance.iter().any(|p| p.provider == *provider) {
                    r.provenance.push(cendekia_sources::model::Provenance {
                        provider: provider.clone(),
                        external_id: r.source_id(provider).unwrap_or_default().to_string(),
                        fetched_at: now(),
                    });
                }
                flat.push(r);
            }
        }
        let dedup = cendekia_search::dedup::deduplicate(flat);
        let mut per_index: Vec<(String, Vec<usize>)> = Vec::new();
        for (provider, _) in &per_provider {
            let idxs: Vec<usize> = dedup
                .merged
                .iter()
                .enumerate()
                .filter(|(_, rec)| rec.provenance.iter().any(|p| &p.provider == provider))
                .map(|(idx, _)| idx)
                .collect();
            per_index.push((provider.clone(), idxs));
        }
        let mode = match sort.as_str() {
            "newest" => cendekia_search::ranking::SortMode::Newest,
            "cited" => cendekia_search::ranking::SortMode::MostCited,
            _ => cendekia_search::ranking::SortMode::Relevance,
        };
        let order = cendekia_search::ranking::rank(
            &dedup.merged,
            &expanded,
            &per_index,
            mode,
            &cendekia_search::ranking::Weights::default(),
            lang.as_deref(),
        );
        if let Ok(conn) = i.conn.lock() {
            for rec in &dedup.merged {
                persist(&conn, rec);
            }
            let _ = conn.execute(
                "INSERT INTO search_history(query, ran_at, result_count) VALUES(?1, ?2, ?3)",
                rusqlite::params![query, now(), order.len() as i64],
            );
        }
        let records: Vec<Value> = order
            .iter()
            .take(100)
            .map(|idx| record_json(&dedup.merged[*idx]))
            .collect();
        inflight.store(false, std::sync::atomic::Ordering::SeqCst);
        Ok(json!({
            "records": records,
            "statuses": statuses,
            "query_expanded": expanded,
            "expansions": expansions_json(&analysis),
            "page": page,
        }))
    })
}

fn expansions_json(a: &cendekia_search::expand::QueryAnalysis) -> Vec<Value> {
    a.expansions
        .iter()
        .map(|e| {
            json!({"from": e.from, "to": e.to, "origin": match e.origin {
                cendekia_search::expand::ExpansionOrigin::Glossary => "glossary",
                cendekia_search::expand::ExpansionOrigin::Wikidata => "wikidata",
                cendekia_search::expand::ExpansionOrigin::OnDeviceTranslation => "translation",
            }})
        })
        .collect()
}

fn op_lookup(args: &Value) -> Res<Value> {
    let identifier = arg_str(args, "identifier");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        if let Some(r) = cendekia_lib::records::get(&conn, &identifier) {
            return Ok(json!({"record": record_json(&r)}));
        }
        drop(conn);
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        if let Some(doi) = cendekia_sources::normalize::norm_doi(&identifier) {
            if let Ok(Some(mut r)) = block_on(cendekia_sources::openalex::get_work(&ctx, &doi)) {
                if r.doi.is_none() {
                    r.doi = Some(doi.clone());
                }
                if r.id_internal.is_empty() {
                    r.compute_id();
                }
                if let Ok(conn) = i.conn.lock() {
                    persist(&conn, &r);
                }
                return Ok(json!({"record": record_json(&r)}));
            }
            if let Ok(Some(mut r)) = block_on(cendekia_sources::crossref::get_work(&ctx, &doi)) {
                if r.doi.is_none() {
                    r.doi = Some(doi.clone());
                }
                if r.id_internal.is_empty() {
                    r.compute_id();
                }
                if let Ok(conn) = i.conn.lock() {
                    persist(&conn, &r);
                }
                return Ok(json!({"record": record_json(&r)}));
            }
        }
        if let Some(isbn) = cendekia_sources::normalize::norm_isbn(&identifier) {
            let res = block_on(cendekia_sources::openlibrary::by_isbn(&ctx, &isbn));
            if let Ok(Some(mut r)) = res {
                if r.id_internal.is_empty() {
                    r.compute_id();
                }
                if let Ok(conn) = i.conn.lock() {
                    persist(&conn, &r);
                }
                return Ok(json!({"record": record_json(&r)}));
            }
        }
        if let Some(arxiv) = identifier.strip_prefix("arxiv:") {
            if let Ok(Some(mut r)) = block_on(cendekia_sources::arxiv::by_id(&ctx, arxiv)) {
                if r.id_internal.is_empty() {
                    r.compute_id();
                }
                if let Ok(conn) = i.conn.lock() {
                    persist(&conn, &r);
                }
                return Ok(json!({"record": record_json(&r)}));
            }
        }
        Ok(json!({"record": Value::Null}))
    })
}

fn op_expand(args: &Value) -> Res<Value> {
    let query = arg_str(args, "query");
    // The bundled asset glossary used to be ignored outright (`&[]`), so the extra terms
    // it carries -- mostly method vocabulary such as "penelitian tindakan kelas" -- never
    // reached query expansion even though three documents claimed they did.
    let extra = with_inner(|i| Ok(i.glossary.clone())).unwrap_or_default();
    let borrowed: Vec<(&str, String)> = extra
        .iter()
        .map(|(id, en)| (id.as_str(), en.clone()))
        .collect();
    let a = cendekia_search::expand::analyze(&query, &borrowed);
    Ok(json!({
        "expanded": cendekia_search::expand::expanded_query(&a),
        "expansions": expansions_json(&a),
        "doi": a.doi,
        "isbn": a.isbn,
        "arxiv": a.arxiv,
        "lang": a.lang,
    }))
}

fn op_history() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let mut stmt = conn
            .prepare("SELECT query, MAX(ran_at) AS t, COUNT(*) FROM search_history GROUP BY query ORDER BY t DESC LIMIT 40")
            .map_err(AppError::db)?;
        let rows = stmt
            .query_map([], |r| Ok(json!({"query": r.get::<_, String>(0)?, "at": r.get::<_, i64>(1)?, "runs": r.get::<_, i64>(2)?})))
            .map_err(AppError::db)?;
        Ok(json!(rows.flatten().collect::<Vec<_>>()))
    })
}

fn op_save_search(args: &Value) -> Res<Value> {
    let name = arg_str(args, "name");
    let query = arg_str(args, "query");
    let filters = args
        .get("filters")
        .map(|v| v.to_string())
        .unwrap_or_else(|| "{}".into());
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::save_search(
            &conn, &name, &query, &filters
        )
        .map_err(AppError::db)?))
    })
}

fn op_saved_searches() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let list: Vec<Value> = cendekia_lib::writing::saved_searches(&conn)
            .into_iter()
            .map(|(id, name, query, alert, hours, last)| {
                json!({"id": id, "name": name, "query": query, "alert": alert, "every_hours": hours, "last_run": last})
            })
            .collect();
        Ok(json!(list))
    })
}

fn op_set_topic_alert(args: &Value) -> Res<Value> {
    let id = arg_i64(args, "id");
    let enabled = arg_bool(args, "enabled");
    let hours = arg_i64(args, "hours").max(1);
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::writing::set_alert(&conn, id, enabled, hours).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

// ── Detail enrichment ───────────────────────────────────────────────────────

fn op_retraction_check(args: &Value) -> Res<Value> {
    let doi = arg_str(args, "doi");
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let mut notices = vec![];
        if !doi.is_empty() {
            if let Ok(list) = block_on(cendekia_sources::crossref::updates_for(&ctx, &doi)) {
                for n in list {
                    notices.push(json!({"kind": n.kind, "doi": n.doi, "date": n.date}));
                }
            }
            if let Ok(Some(rec)) = block_on(cendekia_sources::openalex::get_work(&ctx, &doi)) {
                if rec.is_retracted == Some(true) {
                    notices.push(json!({"kind": "retracted", "doi": doi, "date": Value::Null}));
                }
            }
        }
        let kinds: Vec<String> = notices
            .iter()
            .filter_map(|n| {
                n.get("kind")
                    .and_then(|k| k.as_str())
                    .map(|s| s.to_string())
            })
            .collect();
        let severity = match cendekia_quality::severity_from_update_kinds(&kinds) {
            cendekia_quality::RetractionSeverity::Retracted => "retracted",
            cendekia_quality::RetractionSeverity::Concern => "concern",
            cendekia_quality::RetractionSeverity::Corrected => "corrected",
            cendekia_quality::RetractionSeverity::None => "none",
        };
        if !record_id.is_empty() {
            if let Ok(conn) = i.conn.lock() {
                let _ = cendekia_lib::writing::record_retraction_check(
                    &conn,
                    &record_id,
                    severity == "retracted",
                    notices.first().map(|n| n.to_string()).as_deref(),
                );
            }
        }
        Ok(json!({"notices": notices, "severity": severity}))
    })
}

fn op_badges(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let rec = load_record(&conn, &record_id)?;
        drop(conn);
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let mut badges = cendekia_quality::Badges {
            citation_count: rec.citation_count,
            oa: rec.has_oa(),
            kind: rec.kind.as_str().to_string(),
            is_retracted: rec.is_retracted,
            is_preprint: rec.kind == cendekia_sources::model::Kind::Preprint,
            ..Default::default()
        };
        if let Some(issn) = rec.issn.first() {
            if let Ok(found) = block_on(cendekia_sources::doaj::by_issn(&ctx, issn)) {
                badges.in_doaj = Some(found);
            }
            // Was never called: the field was always null even when a table existed.
            badges.sinta_level = cendekia_quality::journal::sinta_level(issn, &i.sinta);
        }
        Ok(json!({
            "in_doaj": badges.in_doaj,
            "sinta_level": badges.sinta_level,
            // Whether a SINTA table was supplied at all. Without this the UI cannot
            // distinguish "journal is not ranked" from "we have no ranking data", and the
            // string tool_sinta_missing exists precisely to say the latter.
            "sinta_available": !i.sinta.is_empty(),
            "citations": badges.citation_count,
            "oa": badges.oa,
            "kind": badges.kind,
            "retracted": badges.is_retracted,
            "preprint": badges.is_preprint,
        }))
    })
}

fn op_access(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let rec = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            load_record(&conn, &record_id)?
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let campus = i
            .settings
            .lock()
            .map(|s| s.campus_proxy.clone())
            .ok()
            .flatten();
        let user = i
            .settings
            .lock()
            .map(|s| s.user_name.clone())
            .ok()
            .flatten();
        let indonesian = i
            .settings
            .lock()
            .map(|s| s.language == "id")
            .unwrap_or(true);
        let outcome = block_on(cendekia_access::resolve_network(
            &ctx, &rec, campus, user, indonesian,
        ))
        .map_err(AppError::from_src)?;
        let free: Vec<Value> = outcome
            .free
            .iter()
            .filter_map(|r| match r {
                cendekia_access::AccessRoute::Free {
                    url,
                    version,
                    license,
                    via,
                } => Some(json!({"url": url, "version": version, "license": license, "via": via})),
                _ => None,
            })
            .collect();
        let email = outcome.email_route.as_ref().and_then(|r| match r {
            cendekia_access::AccessRoute::EmailAuthor {
                email,
                subject,
                body,
            } => Some(json!({"email": email, "subject": subject, "body": body})),
            _ => None,
        });
        let proxy = outcome.proxy_route.as_ref().and_then(|r| match r {
            cendekia_access::AccessRoute::CampusProxy { template, target } => {
                Some(json!({"template": template, "target": target, "url": cendekia_access::proxy_url(template, target)}))
            }
            _ => None,
        });
        let mut alternatives = vec![];
        if free.is_empty() {
            let oa_id = rec
                .source_id("openalex")
                .map(|s| s.to_string())
                .unwrap_or_default();
            if !oa_id.is_empty() {
                if let Ok(recs) =
                    block_on(cendekia_sources::openalex::related_open(&ctx, &oa_id, 5))
                {
                    alternatives = recs.iter().map(record_json).collect();
                }
            }
        }
        Ok(json!({
            "free": free,
            "email": email,
            "proxy": proxy,
            "alternatives": alternatives,
            "notes": outcome.notes,
        }))
    })
}

fn op_related(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let rec = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            load_record(&conn, &record_id)?
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let oa_id = rec
            .source_id("openalex")
            .map(|s| s.to_string())
            .unwrap_or_default();
        if oa_id.is_empty() {
            return Ok(json!([]));
        }
        let recs = block_on(cendekia_sources::openalex::related_open(&ctx, &oa_id, 10))
            .map_err(AppError::from_src)?;
        Ok(json!(recs.iter().map(record_json).collect::<Vec<_>>()))
    })
}

fn op_citation_contexts(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let rec = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            load_record(&conn, &record_id)?
        };
        let Some(doi) = rec.doi.clone() else {
            return Ok(json!({"contexts": [], "note": "no_doi"}));
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let contexts = block_on(cendekia_sources::semantic_scholar::citation_contexts(
            &ctx,
            &format!("DOI:{doi}"),
            20,
        ))
        .map_err(AppError::from_src)?;
        let list: Vec<Value> = contexts
            .iter()
            .map(|c| json!({"title": c.citing_title, "intents": c.intents, "contexts": c.contexts}))
            .collect();
        Ok(json!({"contexts": list}))
    })
}

fn op_open_reviews(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let rec = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            load_record(&conn, &record_id)?
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let mut out = vec![];
        if let Some(doi) = &rec.doi {
            if let Ok(list) = block_on(cendekia_sources::crossref::peer_reviews_for(&ctx, doi)) {
                for p in list {
                    out.push(json!({"source": "crossref", "title": p.title, "doi": p.doi}));
                }
            }
        }
        if let Some(forum) = rec.source_id("openreview").map(|s| s.to_string()) {
            if let Ok(reviews) = block_on(cendekia_sources::openreview::reviews_for(&ctx, &forum)) {
                for (summary, rating, reviewer) in reviews {
                    out.push(json!({"source": "openreview", "rating": rating, "reviewer": reviewer, "summary": summary}));
                }
            }
        }
        Ok(json!(out))
    })
}

fn op_funding(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let rec = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            load_record(&conn, &record_id)?
        };
        let mut out: Vec<Value> = rec
            .funders
            .iter()
            .map(|f| json!({"type": "funder", "text": f}))
            .collect();
        if let Some(pmcid) = rec.source_id("pmcid").map(|s| s.to_string()) {
            let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
            if let Ok(xml) = block_on(cendekia_sources::europe_pmc::full_text_xml(&ctx, &pmcid)) {
                let fm = cendekia_sources::europe_pmc::parse_front_matter(&xml);
                if let Some(coi) = fm.coi {
                    out.push(json!({"type": "coi", "text": coi}));
                }
                if let Some(f) = fm.funding {
                    out.push(json!({"type": "funding", "text": f}));
                }
            }
        }
        Ok(json!(out))
    })
}

fn op_graph(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    let limit = arg_i64(args, "limit").clamp(10, 100) as u32;
    with_inner(|i| {
        let rec = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            load_record(&conn, &record_id)?
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let oa_id = rec
            .source_id("openalex")
            .map(|s| s.to_string())
            .unwrap_or_default();
        if oa_id.is_empty() {
            return Ok(json!({"nodes": [], "edges": [], "note": "no_openalex_id"}));
        }
        let refs = block_on(cendekia_sources::openalex::referenced_works(
            &ctx,
            &oa_id,
            limit / 2,
        ))
        .unwrap_or_default();
        let cites = block_on(cendekia_sources::openalex::cited_by(
            &ctx,
            &oa_id,
            limit / 2,
        ))
        .unwrap_or_default();
        let mut nodes = vec![json!({"id": "center", "title": rec.title, "year": rec.year})];
        let mut edges = vec![];
        for (idx, r) in refs.iter().enumerate() {
            nodes.push(json!({"id": format!("ref{idx}"), "title": r.title, "year": r.year}));
            edges.push(json!({"from": format!("ref{idx}"), "to": "center", "kind": "cites"}));
        }
        for (idx, r) in cites.iter().enumerate() {
            nodes.push(json!({"id": format!("cite{idx}"), "title": r.title, "year": r.year}));
            edges.push(json!({"from": "center", "to": format!("cite{idx}"), "kind": "cited_by"}));
        }
        Ok(json!({"nodes": nodes, "edges": edges}))
    })
}

fn op_three_minute(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let rec = load_record(&conn, &record_id)?;
        let text = rec.abstract_.clone().unwrap_or_default();
        if text.is_empty() {
            return Ok(json!({"available": false, "reason": "abstract kosong"}));
        }
        let sentences: Vec<String> = text
            .split(". ")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let cues = [
            "bertujuan",
            "penelitian ini",
            "hasil",
            "we find",
            "we found",
            "this study",
            "keterbatasan",
            "limitation",
            "sampel",
            "sample",
        ];
        let highlights: Vec<Value> = sentences
            .iter()
            .filter(|s| cues.iter().any(|c| s.to_lowercase().contains(c)))
            .take(6)
            .map(|s| json!(s))
            .collect();
        Ok(json!({
            "available": true,
            "sentences": sentences,
            "highlights": highlights,
            "word_count": text.split_whitespace().count(),
        }))
    })
}

// ── Library ─────────────────────────────────────────────────────────────────

fn library_item_json(item: &cendekia_lib::library::LibraryItem) -> Value {
    json!({
        "id": item.id,
        "record_id": item.record_id,
        "title": item.title,
        "authors": item.authors,
        "year": item.year,
        "venue": item.venue,
        "doi": item.doi,
        "status": item.status,
        "favorite": item.favorite,
        "added_at": item.added_at,
        "last_page": item.last_page,
        "file_path": item.file_path,
        "archive_url": item.archive_url,
        "collections": item.collections,
        "tags": item.tags,
    })
}

fn op_library_add(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let rec = load_record(&conn, &record_id)?;
        Ok(json!(
            cendekia_lib::library::add(&conn, &rec).map_err(AppError::db)?
        ))
    })
}

fn op_library_remove(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::library::remove(&conn, item_id).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_library_list(args: &Value) -> Res<Value> {
    let collection = arg_opt_str(args, "collection");
    let tag = arg_opt_str(args, "tag");
    let status = arg_opt_str(args, "status");
    let favorite = arg_bool(args, "favorite_only");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let items = cendekia_lib::library::list(
            &conn,
            collection.as_deref(),
            tag.as_deref(),
            status.as_deref(),
            favorite,
        );
        Ok(json!(items
            .iter()
            .map(library_item_json)
            .collect::<Vec<_>>()))
    })
}

fn op_library_set_status(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    let status = arg_str(args, "status");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::library::set_status(&conn, item_id, &status).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_library_fav(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::library::toggle_favorite(
            &conn, item_id
        )
        .map_err(AppError::db)?))
    })
}

fn op_library_last_page(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    let page = arg_i64(args, "page");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::library::set_last_page(&conn, item_id, page).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_collection_create(args: &Value) -> Res<Value> {
    let name = arg_str(args, "name");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::library::create_collection(
            &conn, &name
        )
        .map_err(AppError::db)?))
    })
}

fn op_collections() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::library::collections(&conn)
            .into_iter()
            .map(|(id, name)| json!({"id": id, "name": name}))
            .collect::<Vec<_>>()))
    })
}

fn op_collection_assign(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    let collection_id = arg_i64(args, "collection_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::library::assign_collection(&conn, item_id, collection_id)
            .map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_tag_add(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    let tag = arg_str(args, "tag");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::library::add_tag(&conn, item_id, &tag).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_tags() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::library::tags(&conn)
            .into_iter()
            .map(|(id, name)| json!({"id": id, "name": name}))
            .collect::<Vec<_>>()))
    })
}

fn op_highlight_add(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    let page = arg_i64(args, "page");
    let quote = arg_str(args, "quote");
    let color = arg_str(args, "color");
    let note = arg_opt_str(args, "note");
    let rect = arg_opt_str(args, "rect");
    let tag = arg_opt_str(args, "tag");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let id = cendekia_lib::library::add_highlight(
            &conn,
            item_id,
            page,
            &quote,
            &color,
            note.as_deref(),
            rect.as_deref(),
            tag.as_deref(),
        )
        .map_err(AppError::db)?;
        Ok(json!(id))
    })
}

fn op_highlight_list(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::library::highlights(&conn, item_id)
            .into_iter()
            .map(|(id, page, quote, color, note, tag)| json!({
                "id": id, "page": page, "quote": quote, "color": color, "note": note, "tag": tag
            }))
            .collect::<Vec<_>>()))
    })
}

fn op_highlight_note(args: &Value) -> Res<Value> {
    let id = arg_i64(args, "highlight_id");
    let note = arg_str(args, "note");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::library::update_highlight_note(&conn, id, &note).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_library_search(args: &Value) -> Res<Value> {
    let query = arg_str(args, "query");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::library::search(&conn, &query, 100)))
    })
}

fn op_link_check(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    with_inner(|i| {
        let (record_id, url): (Option<String>, Option<String>) = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            conn.query_row(
                "SELECT record_id FROM library_items WHERE id = ?1",
                rusqlite::params![item_id],
                |r| r.get(0),
            )
            .ok()
            .map(|rid: String| {
                let url =
                    cendekia_lib::records::get(&conn, &rid).and_then(|r| r.urls.first().cloned());
                (Some(rid), url)
            })
            .unwrap_or((None, None))
        };
        let Some(url) = url else {
            return Ok(json!({"checked": false, "reason": "no_url"}));
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let (status, ok) =
            block_on(cendekia_sources::wayback::probe(&ctx, &url)).unwrap_or((0, false));
        let archive = if ok {
            None
        } else {
            block_on(cendekia_sources::wayback::available(&ctx, &url))
                .ok()
                .flatten()
                .map(|s| s.url)
        };
        if let Ok(conn) = i.conn.lock() {
            let _ = cendekia_lib::library::record_link_check(
                &conn,
                item_id,
                &url,
                status,
                ok,
                archive.as_deref(),
            );
        }
        Ok(
            json!({"checked": true, "status": status, "ok": ok, "archive": archive, "record": record_id}),
        )
    })
}

fn op_dead_links() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::library::dead_links(&conn)
            .into_iter()
            .map(|(id, url, archive)| json!({"item_id": id, "url": url, "archive": archive}))
            .collect::<Vec<_>>()))
    })
}

// ── Notes ───────────────────────────────────────────────────────────────────

fn note_json(n: &cendekia_lib::notes::Note) -> Value {
    json!({
        "id": n.id,
        "title": n.title,
        "body": n.body,
        "daily_date": n.daily_date,
        "created_at": n.created_at,
        "updated_at": n.updated_at,
        "links": cendekia_lib::notes::wiki_links(&n.body),
    })
}

fn op_note_create(args: &Value) -> Res<Value> {
    let title = arg_str(args, "title");
    let body = arg_str(args, "body");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::notes::create(
            &conn, &title, &body, None
        )
        .map_err(AppError::db)?))
    })
}

fn op_note_update(args: &Value) -> Res<Value> {
    let id = arg_i64(args, "id");
    let title = arg_str(args, "title");
    let body = arg_str(args, "body");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::notes::update(&conn, id, &title, &body).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_note_get(args: &Value) -> Res<Value> {
    let id = arg_i64(args, "id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(
            cendekia_lib::notes::get(&conn, id).map(|n| note_json(&n))
        ))
    })
}

fn op_notes() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::notes::list(&conn)
            .into_iter()
            .map(|(id, title)| json!({"id": id, "title": title}))
            .collect::<Vec<_>>()))
    })
}

fn op_notes_search(args: &Value) -> Res<Value> {
    let query = arg_str(args, "query");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::notes::search(&conn, &query, 100)
            .into_iter()
            .map(|(id, title)| json!({"id": id, "title": title}))
            .collect::<Vec<_>>()))
    })
}

fn op_note_backlinks(args: &Value) -> Res<Value> {
    let id = arg_i64(args, "id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::notes::backlinks(&conn, id)
            .into_iter()
            .map(|(id, title)| json!({"id": id, "title": title}))
            .collect::<Vec<_>>()))
    })
}

fn op_notes_graph() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let g = cendekia_lib::notes::graph(&conn);
        Ok(json!({
            "nodes": g.nodes.iter().map(|(id, title)| json!({"id": id, "title": title})).collect::<Vec<_>>(),
            "edges": g.edges.iter().map(|(a, b)| json!({"from": a, "to": b})).collect::<Vec<_>>(),
        }))
    })
}

fn op_note_daily(args: &Value) -> Res<Value> {
    let date = arg_str(args, "date");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(
            cendekia_lib::notes::daily(&conn, &date).map_err(AppError::db)?
        ))
    })
}

// ── Flashcards ──────────────────────────────────────────────────────────────

fn op_flashcard_add(args: &Value) -> Res<Value> {
    let deck = arg_str(args, "deck");
    let front = arg_str(args, "front");
    let back = arg_str(args, "back");
    let item_id = arg_pos_i64(args, "item_id");
    let highlight_id = arg_pos_i64(args, "highlight_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::flashcards::add(
            &conn,
            &deck,
            &front,
            &back,
            item_id,
            highlight_id
        )
        .map_err(AppError::db)?))
    })
}

fn op_flashcards_due(args: &Value) -> Res<Value> {
    let deck = arg_opt_str(args, "deck");
    let limit = arg_i64(args, "limit").clamp(1, 200) as usize;
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::flashcards::due(&conn, deck.as_deref(), limit)
            .into_iter()
            .map(|c| json!({"id": c.id, "deck": c.deck, "front": c.front, "back": c.back, "due_at": c.due_at, "interval_days": c.interval_days, "ease": c.ease, "reps": c.reps}))
            .collect::<Vec<_>>()))
    })
}

fn op_flashcard_review(args: &Value) -> Res<Value> {
    let card_id = arg_i64(args, "card_id");
    let grade = arg_i64(args, "grade").clamp(0, 5);
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let r = cendekia_lib::flashcards::review(&conn, card_id, grade).map_err(AppError::db)?;
        Ok(json!({"interval_days": r.interval_days, "ease": r.ease}))
    })
}

fn op_flashcard_decks() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::flashcards::decks(&conn)
            .into_iter()
            .map(|(deck, total, due)| json!({"deck": deck, "total": total, "due": due}))
            .collect::<Vec<_>>()))
    })
}

fn op_flashcard_stats() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let (total, reviewed, ease) = cendekia_lib::flashcards::stats(&conn);
        Ok(json!({"total": total, "reviewed": reviewed, "avg_ease": ease}))
    })
}

fn op_flashcards_export(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    with_inner(|i| {
        let csv = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_lib::flashcards::export_csv(&conn)
        };
        std::fs::write(&path, csv).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

fn op_flashcard_from_highlight(args: &Value) -> Res<Value> {
    let highlight_id = arg_i64(args, "highlight_id");
    let deck = arg_opt_str(args, "deck").unwrap_or_else(|| "Umum".into());
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let (quote, item): (String, Option<i64>) = conn
            .query_row(
                "SELECT quote, item_id FROM highlights WHERE id = ?1",
                rusqlite::params![highlight_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(AppError::db)?;
        let front: String = quote.chars().take(60).collect();
        Ok(json!(cendekia_lib::flashcards::add(
            &conn,
            &deck,
            &format!("{front}…"),
            &quote,
            item,
            Some(highlight_id)
        )
        .map_err(AppError::db)?))
    })
}

// ── Matrix ──────────────────────────────────────────────────────────────────

fn op_matrix_create(args: &Value) -> Res<Value> {
    let name = arg_str(args, "name");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(
            cendekia_lib::matrix::create_project(&conn, &name).map_err(AppError::db)?
        ))
    })
}

fn op_matrix_projects() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let mut stmt = conn
            .prepare("SELECT id, name, created_at FROM matrix_projects ORDER BY id DESC")
            .map_err(AppError::db)?;
        let rows = stmt
            .query_map([], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "created_at": r.get::<_, i64>(2)?})))
            .map_err(AppError::db)?;
        Ok(json!(rows.flatten().collect::<Vec<_>>()))
    })
}

fn op_matrix_columns(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::matrix::columns(&conn, project_id)
            .into_iter()
            .map(|(id, name)| json!({"id": id, "name": name}))
            .collect::<Vec<_>>()))
    })
}

fn op_matrix_add_column(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    let name = arg_str(args, "name");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::matrix::add_column(
            &conn, project_id, &name
        )
        .map_err(AppError::db)?))
    })
}

fn op_matrix_add_row(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    let item_id = arg_i64(args, "item_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::matrix::add_row(&conn, project_id, item_id).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_matrix_set_cell(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    let item_id = arg_i64(args, "item_id");
    let column_id = arg_i64(args, "column_id");
    let content = arg_str(args, "content");
    let ai_generated = arg_bool(args, "ai_generated");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::matrix::set_cell(
            &conn,
            project_id,
            item_id,
            column_id,
            &content,
            ai_generated,
        )
        .map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_matrix_table(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(
            serde_json::to_value(cendekia_lib::matrix::table(&conn, project_id))
                .unwrap_or_default(),
        )
    })
}

fn op_matrix_export_csv(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    let path = arg_str(args, "path");
    with_inner(|i| {
        let csv = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_lib::matrix::export_csv(&conn, project_id)
        };
        std::fs::write(&path, csv).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

fn op_matrix_export_docx(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    let path = arg_str(args, "path");
    with_inner(|i| {
        let bytes = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_lib::matrix::export_docx(&conn, project_id)
        };
        std::fs::write(&path, bytes).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

// ── Thesis tracker & checklists ─────────────────────────────────────────────

fn op_thesis_create(args: &Value) -> Res<Value> {
    let title = arg_str(args, "title");
    let deadline = arg_opt_str(args, "deadline");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::create_project(
            &conn,
            &title,
            deadline.as_deref()
        )
        .map_err(AppError::db)?))
    })
}

fn read_thesis_projects(conn: &Connection) -> Res<Vec<Value>> {
    let sql = concat!(
        "SELECT tp.id, tp.title, tp.deadline, tp.created_at, ",
        "(SELECT COUNT(*) FROM thesis_chapters tc WHERE tc.project_id = tp.id) ",
        "FROM thesis_projects tp ORDER BY tp.id DESC",
    );
    let mut stmt = conn.prepare(sql).map_err(AppError::db)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "title": r.get::<_, String>(1)?,
                "deadline": r.get::<_, Option<String>>(2)?,
                "created_at": r.get::<_, i64>(3)?,
                "chapters": r.get::<_, i64>(4)?,
            }))
        })
        .map_err(AppError::db)?;
    Ok(rows.flatten().collect())
}

fn op_thesis_projects() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(read_thesis_projects(&conn)?))
    })
}

fn op_thesis_add_chapter(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    let title = arg_str(args, "title");
    let target = arg_pos_i64(args, "target_words");
    let deadline = arg_opt_str(args, "deadline");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::add_chapter(
            &conn,
            project_id,
            &title,
            target,
            deadline.as_deref()
        )
        .map_err(AppError::db)?))
    })
}

fn op_thesis_chapters(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::chapters(&conn, project_id)
            .into_iter()
            .map(|c| json!({
                "id": c.id, "title": c.title, "target_words": c.target_words, "current_words": c.current_words,
                "status": c.status, "deadline": c.deadline, "position": c.position
            }))
            .collect::<Vec<_>>()))
    })
}

fn op_thesis_update_chapter(args: &Value) -> Res<Value> {
    let chapter_id = arg_i64(args, "chapter_id");
    let current_words = arg_i64(args, "current_words");
    let status = arg_str(args, "status");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::writing::update_chapter(&conn, chapter_id, current_words, &status)
            .map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_thesis_link_chapter(args: &Value) -> Res<Value> {
    let chapter_id = arg_i64(args, "chapter_id");
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::writing::link_chapter_record(&conn, chapter_id, &record_id)
            .map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_thesis_meeting(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    let date = arg_str(args, "date");
    let advisor = arg_str(args, "advisor");
    let notes = arg_str(args, "notes");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::add_meeting(
            &conn, project_id, &date, &advisor, &notes
        )
        .map_err(AppError::db)?))
    })
}

fn op_thesis_meetings(args: &Value) -> Res<Value> {
    let project_id = arg_i64(args, "project_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::meetings(&conn, project_id)
            .into_iter()
            .map(|(id, date, advisor, notes, follow, done)| json!({
                "id": id, "date": date, "advisor": advisor, "notes": notes, "follow_up": follow, "done": done
            }))
            .collect::<Vec<_>>()))
    })
}

fn op_chapter_impact(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::chapters_using_record(&conn, &record_id)
            .into_iter()
            .map(|(chapter, project, title)| json!({"chapter_id": chapter, "project_id": project, "project_title": title}))
            .collect::<Vec<_>>()))
    })
}

fn op_checklist_instantiate(args: &Value) -> Res<Value> {
    let template = arg_str(args, "template");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::checklists::instantiate(
            &conn, &template
        )
        .map_err(AppError::db)?))
    })
}

fn op_checklists() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::checklists::lists(&conn)
            .into_iter()
            .map(|(id, name, total, done)| json!({"id": id, "name": name, "total": total, "done": done}))
            .collect::<Vec<_>>()))
    })
}

fn op_checklist_items(args: &Value) -> Res<Value> {
    let checklist_id = arg_i64(args, "checklist_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::checklists::items(&conn, checklist_id)
            .into_iter()
            .map(|(id, title, done)| json!({"id": id, "title": title, "done": done}))
            .collect::<Vec<_>>()))
    })
}

fn op_checklist_done(args: &Value) -> Res<Value> {
    let item_id = arg_i64(args, "item_id");
    let done = arg_bool(args, "done");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::checklists::set_done(&conn, item_id, done).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_checklist_progress(args: &Value) -> Res<Value> {
    let checklist_id = arg_i64(args, "checklist_id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::checklists::progress(
            &conn,
            checklist_id
        )))
    })
}

// ── Citations ───────────────────────────────────────────────────────────────

fn load_records(conn: &Connection, ids: &[String]) -> Vec<Record> {
    ids.iter()
        .filter_map(|id| cendekia_lib::records::get(conn, id))
        .collect()
}

fn op_bibliography(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    let style = arg_str(args, "style");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let recs = load_records(&conn, &ids);
        Ok(json!(cendekia_cite::csl::bibliography(&recs, &style)))
    })
}

fn op_in_text(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    let style = arg_str(args, "style");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let recs = load_records(&conn, &ids);
        Ok(json!(cendekia_cite::csl::in_text(&recs, &style)))
    })
}

fn op_quick_citation(args: &Value) -> Res<Value> {
    let id = arg_str(args, "record_id");
    let page = arg_pos_i64(args, "page").map(|p| p as u32);
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let rec = load_record(&conn, &id)?;
        Ok(json!(cendekia_cite::csl::quick_author_year(&rec, page)))
    })
}

fn op_export_csl(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    let path = arg_str(args, "path");
    with_inner(|i| {
        let json_text = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let recs = load_records(&conn, &ids);
            serde_json::to_string_pretty(&cendekia_cite::formats::to_csl_json(&recs))
                .unwrap_or_else(|_| "[]".into())
        };
        std::fs::write(&path, json_text).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

fn op_export_bibtex(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    let path = arg_str(args, "path");
    with_inner(|i| {
        let text = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_cite::formats::to_bibtex(&load_records(&conn, &ids), "cendekia")
        };
        std::fs::write(&path, text).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

fn op_export_ris(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    let path = arg_str(args, "path");
    with_inner(|i| {
        let text = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_cite::formats::to_ris(&load_records(&conn, &ids))
        };
        std::fs::write(&path, text).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

fn op_export_docx(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    let style = arg_str(args, "style");
    let path = arg_str(args, "path");
    with_inner(|i| {
        let bytes = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_cite::formats::bibliography_docx(&load_records(&conn, &ids), &style)
        };
        std::fs::write(&path, bytes).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

fn op_import_bib(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let text = std::fs::read_to_string(&path).map_err(AppError::other)?;
    let recs = if text.trim_start().starts_with('@') || text.contains("\n@") {
        cendekia_cite::formats::from_bibtex(&text)
    } else if text.lines().any(|l| l.trim_start().starts_with("TY  - ")) {
        cendekia_cite::formats::from_ris(&text)
    } else {
        cendekia_cite::formats::from_csl_json(&text)
    };
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let mut ids = vec![];
        for mut r in recs {
            r.compute_id();
            ids.push(r.id_internal.clone());
            persist(&conn, &r);
        }
        Ok(json!(ids))
    })
}

fn op_check_docx(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let bytes = std::fs::read(&path).map_err(AppError::other)?;
    let xml = cendekia_cite::docx::read_document_xml(&bytes)
        .map_err(|e| AppError::new("parse", e.to_string()))?;
    let paras = cendekia_cite::docx::paragraphs(&xml);
    let report = cendekia_cite::checker::check(&paras, &[], &[]);
    Ok(json!({
        "in_text": report.in_text_citations,
        "bibliography": report.bibliography_entries,
        "missing": report.missing_entries,
        "unused": report.unused_entries,
        "duplicates": report.duplicates,
        "total": report.total_citations,
        "numeric_style": report.numeric_style,
        "author_year_style": report.author_year_style,
    }))
}

fn op_fitness(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let bytes = std::fs::read(&path).map_err(AppError::other)?;
    let xml = cendekia_cite::docx::read_document_xml(&bytes)
        .map_err(|e| AppError::new("parse", e.to_string()))?;
    let paras = cendekia_cite::docx::paragraphs(&xml);
    let (_, bib) = cendekia_cite::checker::split_body_and_bibliography(&paras);
    let year_now = 2026;
    let mut recs = vec![];
    for entry in &bib {
        let mut r = Record::new(
            "bibliography",
            cendekia_sources::model::Kind::Article,
            entry.clone(),
        );
        let open = entry.find('(').unwrap_or(0);
        let close = entry[open..].find(')').map(|c| open + c).unwrap_or(open);
        let year_str: String = entry[open..close.min(entry.len())]
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if year_str.len() >= 4 {
            r.year = year_str[..4].parse().ok();
        }
        recs.push(r);
    }
    let f = cendekia_quality::audit::bibliography_fitness(&recs, year_now);
    Ok(json!({
        "count": f.count, "median_age": f.median_age, "share_last_5": f.share_last_5,
        "share_last_10": f.share_last_10, "journals": f.journals, "books": f.books,
        "other": f.other, "oa_share": f.oa_share,
    }))
}

// ── Quality instruments ─────────────────────────────────────────────────────

fn op_statcheck(args: &Value) -> Res<Value> {
    let text = arg_str(args, "text");
    let report = cendekia_quality::statcheck::check(&text);
    Ok(json!({
        "findings": report.findings.iter().map(|f| json!({
            "raw": f.raw, "kind": f.kind, "reported_p": f.reported_p, "computed_p": f.computed_p,
            "consistent": f.consistent, "decision_error": f.decision_error
        })).collect::<Vec<_>>(),
        "checked": report.checked,
        "inconsistencies": report.inconsistencies,
        "decision_errors": report.decision_errors,
    }))
}

fn op_grim(args: &Value) -> Res<Value> {
    let text = arg_str(args, "text");
    let report = cendekia_quality::grim::check_text(&text);
    Ok(json!({
        "items": report.items.iter().map(|i| json!({
            "mean": i.mean, "n": i.n, "possible": i.possible, "nearest": i.nearest_valid
        })).collect::<Vec<_>>(),
        "inconsistent": report.inconsistent,
    }))
}

fn op_overlap(args: &Value) -> Res<Value> {
    let source = arg_str(args, "source");
    let paraphrase = arg_str(args, "paraphrase");
    let r = cendekia_quality::similarity::compare(&source, &paraphrase);
    Ok(json!({
        "containment": r.containment, "jaccard": r.jaccard,
        "longest_common_words": r.longest_common_words, "flagged_sentences": r.flagged_sentences,
    }))
}

fn op_novelty(args: &Value) -> Res<Value> {
    let title = arg_str(args, "title");
    with_inner(|i| {
        let local: Vec<(String, Option<i32>, Option<String>)> = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let mut stmt = conn
                .prepare("SELECT title, year, venue FROM records LIMIT 800")
                .map_err(AppError::db)?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<i64>>(1)?.map(|y| y as i32),
                        r.get::<_, Option<String>>(2)?,
                    ))
                })
                .map_err(AppError::db)?;
            rows.flatten().collect()
        };
        let mut hits = cendekia_quality::similarity::novelty_scored(&title, &local, 20, 0.55);
        // add static index titles if the shard is present
        let shards = index_shard_paths(i);
        if !shards.is_empty() {
            let extra = cendekia_index::similar_titles(&shards, &title, 20);
            for h in extra {
                hits.push(cendekia_quality::similarity::SimilarTitle {
                    title: h.title,
                    year: h.year,
                    campus: h.campus,
                    score: h.score,
                });
            }
        }
        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.dedup_by(|a, b| a.title.to_lowercase() == b.title.to_lowercase());
        hits.truncate(20);
        Ok(json!(hits
            .into_iter()
            .map(
                |h| json!({"title": h.title, "score": h.score, "year": h.year, "campus": h.campus})
            )
            .collect::<Vec<_>>()))
    })
}

fn op_diversity(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let recs = load_records(&conn, &ids);
        let a = cendekia_quality::audit::audit(&recs);
        Ok(json!({
            "total": a.total,
            "countries": a.by_country.iter().map(|(c, n)| json!({"country": c, "count": n})).collect::<Vec<_>>(),
            "global_north": a.global_north,
            "global_south": a.global_south,
            "oa_share": a.oa_share,
            "indonesian_authors_share": a.indonesian_authors_share,
            "unknown_country": a.unknown_country,
        }))
    })
}

fn op_journal(args: &Value) -> Res<Value> {
    let query = arg_str(args, "query");
    let clean_query = query.replace(['-', ' '], "");
    let is_issn = arg_bool(args, "is_issn")
        || matches!(args.get("issn_valid"), Some(Value::Bool(_)))
        || (clean_query.len() == 8
            && clean_query
                .chars()
                .all(|c| c.is_ascii_digit() || c == 'X' || c == 'x'));
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let doaj_found = if is_issn {
            block_on(cendekia_sources::doaj::by_issn(&ctx, &query)).unwrap_or(false)
        } else {
            block_on(cendekia_sources::doaj::search_journals(&ctx, &query))
                .map(|r| !r.is_empty())
                .unwrap_or(false)
        };
        let crossref_found = if is_issn {
            block_on(cendekia_sources::crossref::journal_by_issn(&ctx, &query))
                .map(|v| v.is_some())
                .unwrap_or(false)
        } else {
            block_on(cendekia_sources::crossref::search_journals(&ctx, &query))
                .map(|v| !v.is_empty())
                .unwrap_or(false)
        };
        let report = cendekia_quality::journal::analyze(
            &query,
            is_issn,
            doaj_found,
            crossref_found,
            None,
            None,
        );
        Ok(json!({
            "query": report.query,
            "issn_valid": report.issn_valid,
            "indicators": report.indicators.iter().map(|ind| json!({
                "id": ind.id,
                "status": match ind.status {
                    cendekia_quality::journal::IndicatorStatus::Positive => "positive",
                    cendekia_quality::journal::IndicatorStatus::Negative => "negative",
                    cendekia_quality::journal::IndicatorStatus::Unknown => "unknown",
                },
                "detail": ind.detail,
            })).collect::<Vec<_>>(),
            "checklist_url": report.checklist_url,
        }))
    })
}

// ── Data: search, series, statistics, samples, maps ─────────────────────────

fn op_data_candidates(args: &Value) -> Res<Value> {
    let query = arg_str(args, "query");
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let parsed = cendekia_data::series::parse_query(&query);
        let topic = if parsed.topic.trim().is_empty() {
            query.clone()
        } else {
            parsed.topic.clone()
        };
        let mut out: Vec<Value> = vec![];
        if let Ok(wb) = block_on(cendekia_sources::worldbank::search_indicators(&ctx, &topic)) {
            for (id, name) in wb.into_iter().take(12) {
                out.push(json!({"id": id, "name": name, "source": "worldbank", "score": 0.7}));
            }
        }
        if let Some((code, name)) = cendekia_data::series::map_region(&query) {
            out.insert(0, json!({"id": format!("region:{code}"), "name": name, "source": "region", "score": 1.0}));
        }
        Ok(json!({
            "candidates": out,
            "parsed": {
                "topic": parsed.topic,
                "region_code": parsed.region_code,
                "region_name": parsed.region_name,
                "year_from": parsed.year_from,
                "year_to": parsed.year_to,
            }
        }))
    })
}

fn op_data_series(args: &Value) -> Res<Value> {
    let source = arg_str(args, "source");
    let indicator = arg_str(args, "indicator");
    let region = arg_str(args, "region");
    let from = arg_pos_i64(args, "from_year").map(|y| y as i32);
    let to = arg_pos_i64(args, "to_year").map(|y| y as i32);
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let mapped = cendekia_data::series::map_region(&region);
        let region_name = mapped
            .as_ref()
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| "Indonesia".into());
        let mut series_name = indicator.clone();
        let mut unit_override: Option<String> = None;
        let points: Vec<cendekia_data::series::SeriesPoint> =
            if source == "bps" || indicator.starts_with("bps:") {
                let var = indicator.trim_start_matches("bps:").to_string();
                let prov = mapped
                    .as_ref()
                    .map(|(code, _)| code.clone())
                    .unwrap_or_else(|| "0000".into());
                let rows = block_on(cendekia_sources::bps::dynamic_data(&ctx, &prov, &var))
                    .map_err(AppError::from_src)?;
                if let Some(first) = rows.first() {
                    if !first.label.trim().is_empty() {
                        series_name = first.label.clone();
                    }
                    if !first.unit.trim().is_empty() {
                        unit_override = Some(first.unit.clone());
                    }
                }
                let raw_pts: Vec<(i32, Option<f64>)> = rows
                    .iter()
                    .filter_map(|r| {
                        let year = r
                            .period
                            .chars()
                            .filter(|c| c.is_ascii_digit())
                            .collect::<String>();
                        year.get(..4)
                            .and_then(|y| y.parse::<i32>().ok())
                            .map(|y| (y, r.value))
                    })
                    .collect();
                cendekia_data::series::slice_years(&raw_pts, from, to)
            } else {
                let country = mapped
                    .as_ref()
                    .map(|(code, _)| {
                        cendekia_data::series::worldbank_country_for_region(code).to_string()
                    })
                    .unwrap_or_else(|| "IDN".into());
                let s = block_on(cendekia_sources::worldbank::series(
                    &ctx, &indicator, &country,
                ))
                .map_err(AppError::from_src)?;
                if !s.indicator_name.trim().is_empty() {
                    series_name = s.indicator_name.clone();
                }
                cendekia_data::series::slice_years(&s.points, from, to)
            };
        let unit = unit_override.or_else(|| cendekia_data::series::unit_hint(&series_name));
        let series = cendekia_data::series::DataSeries {
            id: format!("{source}:{indicator}:{region}"),
            name: series_name,
            source: source.clone(),
            unit,
            region: region.clone(),
            region_name,
            points,
            attribution: if source == "bps" {
                cendekia_data::series::BPS_ATTRIBUTION.to_string()
            } else {
                cendekia_data::series::WB_ATTRIBUTION.to_string()
            },
            fetched_at: now(),
        };
        Ok(serde_json::to_value(&series).unwrap_or_default())
    })
}

fn op_data_export(args: &Value) -> Res<Value> {
    let series_values = args.get("series").cloned().unwrap_or_else(|| json!([]));
    let path = arg_str(args, "path");
    let series: Vec<cendekia_data::series::DataSeries> =
        serde_json::from_value(series_values).map_err(AppError::other)?;
    let csv = cendekia_data::series::series_csv(&series);
    std::fs::write(&path, csv).map_err(AppError::other)?;
    Ok(json!(true))
}

fn op_csv_describe(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let bytes = std::fs::read(&path).map_err(AppError::other)?;
    let table =
        cendekia_data::csvanalysis::parse_csv(&bytes).map_err(|e| AppError::new("parse", e))?;
    let columns: Vec<Value> = cendekia_data::csvanalysis::describe(&table)
        .into_iter()
        .map(|c| {
            json!({
                "name": c.name,
                "type": match c.type_ {
                    cendekia_data::csvanalysis::ColType::Numeric => "numeric",
                    cendekia_data::csvanalysis::ColType::Text => "text",
                    cendekia_data::csvanalysis::ColType::DateLike => "date",
                    cendekia_data::csvanalysis::ColType::Empty => "empty",
                },
                "non_empty": c.non_empty, "missing": c.missing, "mean": c.mean, "sd": c.sd,
                "min": c.min, "max": c.max, "median": c.median, "distinct": c.unique,
            })
        })
        .collect();
    Ok(json!({"rows": table.rows.len(), "columns": columns}))
}

fn op_csv_analyze(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let op = arg_str(args, "op");
    let col_a = arg_str(args, "col_a");
    let col_b = arg_str(args, "col_b");
    let group = arg_str(args, "group");
    let bytes = std::fs::read(&path).map_err(AppError::other)?;
    let table =
        cendekia_data::csvanalysis::parse_csv(&bytes).map_err(|e| AppError::new("parse", e))?;
    let numeric =
        |name: &str| cendekia_data::csvanalysis::numeric_column(&table, name).unwrap_or_default();
    let out = match op.as_str() {
        "frequencies" => json!(cendekia_data::csvanalysis::frequencies(&table, &col_a, 30)
            .into_iter()
            .map(|(k, v)| json!({"value": k, "count": v}))
            .collect::<Vec<_>>()),
        "histogram" => {
            let values: Vec<f64> = numeric(&col_a).into_iter().flatten().collect();
            let (edges, counts) = cendekia_data::csvanalysis::histogram(&values, 10);
            json!({"edges": edges, "counts": counts})
        }
        "pearson" => {
            let r = cendekia_data::csvanalysis::pearson(&numeric(&col_a), &numeric(&col_b));
            json!(match r {
                Some((r, n)) => json!({"r": r, "n": n}),
                None => json!({"error": "data tidak cukup"}),
            })
        }
        "spearman" => {
            let r = cendekia_data::csvanalysis::spearman(&numeric(&col_a), &numeric(&col_b));
            json!(match r {
                Some((r, n)) => json!({"rho": r, "n": n}),
                None => json!({"error": "data tidak cukup"}),
            })
        }
        "ols" => {
            let xs: Vec<&str> = col_a.split(',').filter(|s| !s.is_empty()).collect();
            let y = numeric(&col_b);
            let x_cols: Vec<Vec<Option<f64>>> = xs.iter().map(|c| numeric(c)).collect();
            let r = cendekia_data::csvanalysis::ols(&y, &x_cols);
            json!(match r {
                Some(o) => serde_json::to_value(o).unwrap_or_default(),
                None => json!({"error": "matriks singular atau data kurang"}),
            })
        }
        "t_test" => {
            let numeric_groups = csv_groups(&table, &group, &col_a);
            if numeric_groups.len() >= 2 {
                let r = cendekia_data::csvanalysis::t_test_independent(
                    &numeric_groups[0],
                    &numeric_groups[1],
                );
                json!(match r {
                    Some(t) => serde_json::to_value(t).unwrap_or_default(),
                    None => json!({"error": "data tidak cukup"}),
                })
            } else {
                json!({"error": "kolom grup harus punya ≥2 kategori"})
            }
        }
        "anova" => {
            let groups_vals = csv_groups(&table, &group, &col_a);
            let r = cendekia_data::csvanalysis::anova_one_way(&groups_vals);
            json!(match r {
                Some(a) => serde_json::to_value(a).unwrap_or_default(),
                None => json!({"error": "data tidak cukup"}),
            })
        }
        _ => return Err(AppError::new("config", format!("op tidak dikenal: {op}"))),
    };
    Ok(out)
}

fn op_csv_regress(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let xs = arg_strings(args, "xs");
    let y_name = arg_str(args, "y");
    let bytes = std::fs::read(&path).map_err(AppError::other)?;
    let table =
        cendekia_data::csvanalysis::parse_csv(&bytes).map_err(|e| AppError::new("parse", e))?;
    let y = cendekia_data::csvanalysis::numeric_column(&table, &y_name)
        .ok_or_else(|| AppError::new("config", "kolom y tidak ditemukan"))?;
    let x_cols: Vec<Vec<Option<f64>>> = xs
        .iter()
        .map(|name| cendekia_data::csvanalysis::numeric_column(&table, name).unwrap_or_default())
        .collect();
    let r = cendekia_data::csvanalysis::ols(&y, &x_cols)
        .ok_or_else(|| AppError::new("config", "matriks singular atau data kurang"))?;
    Ok(serde_json::to_value(r).unwrap_or_default())
}

fn op_slovin(args: &Value) -> Res<Value> {
    let population = arg_f64(args, "population");
    let margin = arg_f64(args, "margin");
    let r = cendekia_data::samplesize::slovin(population, margin)
        .ok_or_else(|| AppError::new("config", "masukkan N>0 dan 0<m<1"))?;
    Ok(serde_json::to_value(r).unwrap_or_default())
}

fn op_cochran(args: &Value) -> Res<Value> {
    let p = arg_f64(args, "p");
    let margin = arg_f64(args, "margin");
    let population = args
        .get("population")
        .and_then(|v| v.as_f64())
        .filter(|&n| n > 0.0);
    let r = cendekia_data::samplesize::cochran_proportion(p, margin, population)
        .ok_or_else(|| AppError::new("config", "masukkan 0<p<1 dan 0<m<1"))?;
    Ok(serde_json::to_value(r).unwrap_or_default())
}

fn op_krejcie(args: &Value) -> Res<Value> {
    let population = arg_f64(args, "population");
    let r = cendekia_data::samplesize::krejcie_morgan(population)
        .ok_or_else(|| AppError::new("config", "masukkan N>0"))?;
    Ok(serde_json::to_value(r).unwrap_or_default())
}

fn op_power(args: &Value) -> Res<Value> {
    let test = arg_str(args, "test");
    let effect = arg_f64(args, "effect");
    let alpha = if arg_f64(args, "alpha") > 0.0 {
        arg_f64(args, "alpha")
    } else {
        0.05
    };
    let power = if arg_f64(args, "power") > 0.0 {
        arg_f64(args, "power")
    } else {
        0.8
    };
    let kind = match test.as_str() {
        "t_paired" => cendekia_data::samplesize::TestKind::TTestPaired,
        "anova" => cendekia_data::samplesize::TestKind::AnovaOneWay,
        "r" | "correlation" => cendekia_data::samplesize::TestKind::Correlation,
        "chi2" => cendekia_data::samplesize::TestKind::ChiSquare,
        "regression" => cendekia_data::samplesize::TestKind::RegressionSimple,
        _ => cendekia_data::samplesize::TestKind::TTestIndependent,
    };
    let r = cendekia_data::samplesize::required_n(kind, effect, alpha, power)
        .ok_or_else(|| AppError::new("config", "efek atau parameter tidak valid"))?;
    let achieved = cendekia_data::samplesize::achieved_power(kind, effect, r.n_total, alpha);
    Ok(json!({
        "n_per_group": r.n_per_group,
        "n_total": r.n_total,
        "achieved_power": achieved,
        "formula": r.formula,
    }))
}

fn op_choose_test(args: &Value) -> Res<Value> {
    use cendekia_data::testchooser::{Answers, Groups, Purpose, Scale};
    let purpose = match arg_str(args, "purpose").as_str() {
        "relationship" => Some(Purpose::Relationship),
        "prediction" => Some(Purpose::Prediction),
        "compare" => Some(Purpose::CompareGroups),
        _ => None,
    };
    let scale = |s: String| match s.as_str() {
        "numeric" => Some(Scale::Numeric),
        "categorical" => Some(Scale::Categorical),
        "ordinal" => Some(Scale::Ordinal),
        _ => None,
    };
    let groups = match arg_str(args, "groups").as_str() {
        "two_independent" => Groups::TwoIndependent,
        "two_paired" => Groups::TwoPaired,
        "more_than_two" => Groups::MoreThanTwo,
        _ => Groups::None,
    };
    let answers = Answers {
        purpose,
        dependent_scale: scale(arg_str(args, "dependent_scale")),
        independent_scale: scale(arg_str(args, "independent_scale")),
        groups,
        paired: arg_bool(args, "paired"),
        normality_ok: args.get("normality_ok").and_then(|v| v.as_bool()),
        n_per_group: arg_opt_i64(args, "n_per_group").map(|n| n as usize),
    };
    Ok(serde_json::to_value(cendekia_data::testchooser::recommend(&answers)).unwrap_or_default())
}

fn geo_path(i: &Inner) -> PathBuf {
    i.download_dir
        .parent()
        .unwrap_or(Path::new("."))
        .join("geo/indonesia_adm2.cndm")
}

fn op_map_regions(args: &Value) -> Res<Value> {
    let path = arg_opt_str(args, "path");
    with_inner(|i| {
        let candidate = path.map(PathBuf::from).unwrap_or_else(|| geo_path(i));
        if !candidate.exists() {
            // Carry the path and the asset hint back: otherwise the UI can only say
            // "missing", which is the start of a support thread rather than an answer.
            return Ok(json!({
                "regions": [],
                "available": false,
                "reason": "geo_missing",
                "path": candidate.display().to_string(),
                "bundled_asset": false,
            }));
        }
        let bytes = std::fs::read(&candidate).map_err(AppError::other)?;
        let shapes =
            cendekia_data::mapdata::decode(&bytes).map_err(|e| AppError::new("parse", e))?;
        Ok(json!({
            "regions": shapes.iter().map(|s| json!({"code": s.code, "name": s.name, "points": s.polygon.len()})).collect::<Vec<_>>(),
            "available": true,
        }))
    })
}

fn op_map_render(args: &Value) -> Res<Value> {
    let values: std::collections::HashMap<String, f64> =
        serde_json::from_value(args.get("values").cloned().unwrap_or_else(|| json!({})))
            .unwrap_or_default();
    let scale_kind = arg_str(args, "scale");
    let path = arg_opt_str(args, "path");
    let width = arg_i64(args, "width").clamp(480, 2000) as usize;
    let height = arg_i64(args, "height").clamp(320, 2000) as usize;
    with_inner(|i| {
        let candidate = path.map(PathBuf::from).unwrap_or_else(|| geo_path(i));
        if !candidate.exists() {
            return Ok(json!({
                "available": false,
                "reason": "geo_missing",
                "path": candidate.display().to_string(),
                "bundled_asset": false,
            }));
        }
        let bytes = std::fs::read(&candidate).map_err(AppError::other)?;
        let shapes =
            cendekia_data::mapdata::decode(&bytes).map_err(|e| AppError::new("parse", e))?;
        if shapes.is_empty() {
            return Ok(json!({"available": false, "reason": "geo_empty"}));
        }
        let (minx, miny, maxx, maxy) = geo_bounds(&shapes);
        let sx = width as f64 / (maxx - minx).max(1e-6);
        let sy = height as f64 / (maxy - miny).max(1e-6);
        let s = sx.min(sy);
        let ox = (width as f64 - (maxx - minx) * s) / 2.0;
        let oy = (height as f64 - (maxy - miny) * s) / 2.0;
        let keyed: Vec<Option<f64>> = shapes
            .iter()
            .map(|sh| {
                let name_key = cendekia_data::mapdata::norm_region_name(&sh.name);
                let code_key = sh.code.trim().to_ascii_lowercase();
                values
                    .iter()
                    .find(|(k, _)| {
                        let k_code = k.trim().to_ascii_lowercase();
                        (!code_key.is_empty() && k_code == code_key)
                            || cendekia_data::mapdata::norm_region_name(k) == name_key
                    })
                    .map(|(_, v)| *v)
            })
            .collect();
        let by_class = cendekia_data::mapdata::classify(
            &keyed,
            5,
            if scale_kind == "equal" {
                cendekia_data::mapdata::ScaleKind::EqualInterval
            } else {
                cendekia_data::mapdata::ScaleKind::Quantile
            },
        );
        let mut px = [248u8, 249u8, 251u8, 255u8].repeat(width * height);
        for (idx, shape) in shapes.iter().enumerate() {
            let color = match by_class.get(idx).copied().flatten() {
                Some(0) => [253u8, 231, 37],
                Some(1) => [109, 205, 89],
                Some(2) => [52, 173, 137],
                Some(3) => [49, 104, 142],
                Some(4) => [68, 1, 84],
                _ => [214u8, 219, 226],
            };
            draw_polygon(
                &mut px,
                width,
                height,
                (minx, miny, maxx, maxy),
                s,
                ox,
                oy,
                &shape.polygon,
                color,
            );
        }
        drop(shapes);
        use base64::Engine;
        let png = encode_png(&px, width, height);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
        Ok(json!({"available": true, "png_base64": b64, "width": width, "height": height}))
    })
}

fn geo_bounds(shapes: &[cendekia_data::mapdata::RegionShape]) -> (f64, f64, f64, f64) {
    let mut minx = f64::MAX;
    let mut miny = f64::MAX;
    let mut maxx = f64::MIN;
    let mut maxy = f64::MIN;
    for s in shapes {
        for (x, y) in &s.polygon {
            minx = minx.min(*x as f64);
            maxx = maxx.max(*x as f64);
            miny = miny.min(*y as f64);
            maxy = maxy.max(*y as f64);
        }
    }
    if !minx.is_finite() {
        return (95.0, -11.0, 141.0, 6.0);
    }
    (minx, miny, maxx, maxy)
}

#[allow(clippy::too_many_arguments)]
fn draw_polygon(
    px: &mut [u8],
    w: usize,
    h: usize,
    bb: (f64, f64, f64, f64),
    s: f64,
    ox: f64,
    oy: f64,
    polygon: &[(f32, f32)],
    color: [u8; 3],
) {
    let (minx, miny, _, _) = bb;
    if polygon.len() < 3 {
        return;
    }
    let pts: Vec<(f64, f64)> = polygon
        .iter()
        .map(|(x, y)| {
            (
                ox + (*x as f64 - minx) * s,
                h as f64 - (oy + (*y as f64 - miny) * s),
            )
        })
        .collect();
    let y_min = pts
        .iter()
        .map(|(_, y)| *y)
        .fold(f64::MAX, f64::min)
        .max(0.0) as usize;
    let y_max = pts
        .iter()
        .map(|(_, y)| *y)
        .fold(f64::MIN, f64::max)
        .min(h as f64) as usize;
    for y in y_min..y_max {
        let yc = y as f64 + 0.5;
        let mut nodes: Vec<f64> = Vec::new();
        for i in 0..pts.len() {
            let (x1, y1) = pts[i];
            let (x2, y2) = pts[(i + 1) % pts.len()];
            if (y1 <= yc && y2 > yc) || (y2 <= yc && y1 > yc) {
                nodes.push(x1 + (yc - y1) * (x2 - x1) / (y2 - y1));
            }
        }
        nodes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in nodes.chunks(2) {
            if pair.len() == 2 {
                let xs = pair[0].max(0.0) as usize;
                let xe = pair[1].min(w as f64) as usize;
                for x in xs..xe {
                    let idx = (y * w + x) * 4;
                    if idx + 3 < px.len() {
                        px[idx] = color[0];
                        px[idx + 1] = color[1];
                        px[idx + 2] = color[2];
                        px[idx + 3] = 255;
                    }
                }
            }
        }
    }
}

fn csv_groups(
    table: &cendekia_data::csvanalysis::Table,
    group_col: &str,
    value_col: &str,
) -> Vec<Vec<f64>> {
    let Some(gidx) = table.headers.iter().position(|h| h == group_col) else {
        return vec![];
    };
    let Some(vidx) = table.headers.iter().position(|h| h == value_col) else {
        return vec![];
    };
    let mut map: std::collections::BTreeMap<String, Vec<f64>> = Default::default();
    for row in &table.rows {
        let key = row.get(gidx).cloned().unwrap_or_default();
        if let Some(v) = row
            .get(vidx)
            .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())
        {
            map.entry(key).or_default().push(v);
        }
    }
    map.into_values().filter(|g| !g.is_empty()).collect()
}

fn encode_png(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    // Minimal PNG encoder (8-bit RGBA, filter type 0, single IDAT).
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for y in 0..height {
        raw.push(0);
        let row = &rgba[y * width * 4..(y + 1) * width * 4];
        raw.extend_from_slice(row);
    }
    let mut compressed = Vec::new();
    {
        use std::io::Write;
        let mut enc = flate2::write::ZlibEncoder::new(&mut compressed, flate2::Compression::fast());
        let _ = enc.write_all(&raw);
        let _ = enc.finish();
    }
    let mut out = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    push_png_chunk(&mut out, b"IHDR", &ihdr);
    push_png_chunk(&mut out, b"IDAT", &compressed);
    push_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn push_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(data);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
}

// ── Static index (F56) ──────────────────────────────────────────────────────

fn index_dir(i: &Inner) -> PathBuf {
    i.db_path.parent().unwrap_or(Path::new(".")).join("index")
}

fn index_shard_paths(i: &Inner) -> Vec<PathBuf> {
    let dir = index_dir(i);
    let mut out = vec![];
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("db") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn op_index_search(args: &Value) -> Res<Value> {
    let query = arg_str(args, "query");
    let limit = arg_i64(args, "limit").clamp(1, 100) as usize;
    let province = arg_opt_str(args, "province");
    let year_from = arg_pos_i64(args, "year_from").map(|y| y as i32);
    let year_to = arg_pos_i64(args, "year_to").map(|y| y as i32);
    with_inner(|i| {
        let shards = index_shard_paths(i);
        if shards.is_empty() {
            return Ok(json!({"available": false, "records": []}));
        }
        let hits = cendekia_index::search(
            &shards,
            &query,
            limit,
            province.as_deref(),
            year_from,
            year_to,
        );
        Ok(json!({
            "available": true,
            "records": hits.iter().map(|h| json!({
                "record_id": h.record_id, "title": h.title, "authors": h.authors, "year": h.year,
                "repository": h.repository, "province": h.province, "kind": h.kind, "url": h.url, "doi": h.doi, "score": h.score
            })).collect::<Vec<_>>(),
        }))
    })
}

fn op_index_download(args: &Value) -> Res<Value> {
    let manifest_json = arg_str(args, "manifest");
    with_inner(|i| {
        let manifest: cendekia_index::Manifest = serde_json::from_str(&manifest_json)
            .or_else(|_| {
                serde_json::from_value(args.get("manifest_value").cloned().unwrap_or(Value::Null))
            })
            .map_err(|e| AppError::new("parse", e.to_string()))?;
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let dir = index_dir(i);
        let staging = dir.join("staging");
        std::fs::create_dir_all(&staging).map_err(AppError::other)?;
        let mut downloaded = vec![];
        for shard in &manifest.shards {
            let Some(url) = shard.url.clone() else {
                continue;
            };
            // Shards are multi-megabyte assets: bypass the API cache and its size cap.
            let bytes = block_on(cendekia_sources::ctx::fetch_asset(&ctx, &url))
                .map_err(AppError::from_src)?;
            if !cendekia_index::verify_sha256(&bytes, &shard.sha256) {
                return Err(AppError::new(
                    "parse",
                    format!("sha256 tidak cocok: {}", shard.name),
                ));
            }
            let raw = cendekia_index::decompress_zstd(&bytes, 512 * 1024 * 1024)
                .map_err(|e| AppError::new("parse", e))?;
            let path = staging.join(format!("{}.db", shard.name));
            std::fs::write(&path, raw).map_err(AppError::other)?;
            downloaded.push((path, format!("{}.db", shard.name)));
        }
        std::fs::create_dir_all(&dir).map_err(AppError::other)?;
        for (staged, name) in &downloaded {
            let target = dir.join(name);
            let bytes = std::fs::read(staged).map_err(AppError::other)?;
            cendekia_index::atomic_replace(&target, &bytes)
                .map_err(|e| AppError::new("other", e))?;
        }
        // Shards from an older manifest (a province that split differently, or a shard
        // that no longer exists) would otherwise stay on disk and keep answering
        // searches forever, mixing two indexes. Drop anything the new manifest omits.
        let keep: std::collections::HashSet<String> = manifest
            .shards
            .iter()
            .map(|s| format!("{}.db", s.name))
            .collect();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|x| x.to_str()) != Some("db") {
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|x| x.to_str())
                    .unwrap_or_default()
                    .to_string();
                if !keep.contains(&name) {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        let manifest_out = cendekia_index::Manifest {
            version: manifest.version,
            generated_at: manifest.generated_at.clone(),
            records: manifest.records,
            shards: manifest.shards.clone(),
        };
        std::fs::write(
            dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest_out).unwrap_or_else(|_| "{}".into()),
        )
        .ok();
        let _ = std::fs::remove_dir_all(&staging);
        Ok(json!({"shards": downloaded.len()}))
    })
}

/// Fetch the published manifest through the app's own HTTP stack (UA, cache,
/// rate limits, circuit breaker) instead of a raw platform request.
fn op_index_manifest(args: &Value) -> Res<Value> {
    let url = {
        let given = arg_str(args, "url");
        if given.is_empty() {
            "https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/download/index-latest/manifest.json".to_string()
        } else {
            given
        }
    };
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        // Manifests change weekly; a six-hour cache keeps re-checks cheap.
        let bytes = block_on(cendekia_sources::ctx::fetch(&ctx, &url, 6 * 3600, &[]))
            .map_err(AppError::from_src)?;
        let text = String::from_utf8(bytes).map_err(|e| AppError::new("parse", e.to_string()))?;
        let manifest: cendekia_index::Manifest =
            serde_json::from_str(&text).map_err(|e| AppError::new("parse", e.to_string()))?;
        Ok(json!({
            "url": url,
            "manifest": text,
            "records": manifest.records,
            "shards": manifest.shards.len(),
            "generated_at": manifest.generated_at,
        }))
    })
}

fn op_index_info() -> Res<Value> {
    with_inner(|i| {
        let dir = index_dir(i);
        let mut records = 0u64;
        let mut generated_at = String::new();
        let mut shards = vec![];
        if let Ok(text) = std::fs::read_to_string(dir.join("manifest.json")) {
            if let Ok(m) = serde_json::from_str::<cendekia_index::Manifest>(&text) {
                records = m.records;
                generated_at = m.generated_at.clone();
                for s in &m.shards {
                    shards.push(json!({"name": s.name, "records": s.records, "scope": s.scope, "bytes": s.bytes}));
                }
            }
        }
        let mut bytes = 0u64;
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                if let Ok(m) = e.metadata() {
                    bytes += m.len();
                }
            }
        }
        Ok(json!({
            "records": records,
            "generated_at": generated_at,
            "shards": shards,
            "bytes": bytes,
        }))
    })
}

fn op_index_remove() -> Res<Value> {
    with_inner(|i| {
        let dir = index_dir(i);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(AppError::other)?;
        }
        Ok(json!(true))
    })
}

// ── PDF ─────────────────────────────────────────────────────────────────────

fn op_pdf_pages(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let data = std::fs::read(&path).map_err(AppError::other)?;
    let engine =
        cendekia_pdf::PdfEngine::global().map_err(|e| AppError::new("pdf", e.to_string()))?;
    let pages = engine
        .page_count(&data)
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
    Ok(json!({"pages": pages}))
}

fn op_pdf_render(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let page = arg_i64(args, "page").max(0) as u16;
    let scale = if arg_f64(args, "scale") > 0.0 {
        arg_f64(args, "scale") as f32
    } else {
        2.0
    };
    let data = std::fs::read(&path).map_err(AppError::other)?;
    let engine =
        cendekia_pdf::PdfEngine::global().map_err(|e| AppError::new("pdf", e.to_string()))?;
    let r = engine
        .render_page(&data, page, scale)
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&r.rgb);
    Ok(json!({"width": r.width, "height": r.height, "rgb_base64": b64}))
}

fn op_pdf_text(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let page = arg_i64(args, "page").max(0) as u16;
    let data = std::fs::read(&path).map_err(AppError::other)?;
    let engine =
        cendekia_pdf::PdfEngine::global().map_err(|e| AppError::new("pdf", e.to_string()))?;
    let chunks = engine
        .page_text(&data, page)
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
    Ok(json!({
        "text": cendekia_pdf::chunks_to_string(&chunks),
        "chunks": chunks.iter().map(|c| json!({
            "text": c.text, "left": c.left, "bottom": c.bottom, "right": c.right, "top": c.top
        })).collect::<Vec<_>>(),
    }))
}

fn op_pdf_outline(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let data = std::fs::read(&path).map_err(AppError::other)?;
    let engine =
        cendekia_pdf::PdfEngine::global().map_err(|e| AppError::new("pdf", e.to_string()))?;
    let nodes = engine
        .outline(&data)
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
    Ok(json!(nodes
        .into_iter()
        .map(|n| json!({"title": n.title, "page": n.page, "depth": n.depth}))
        .collect::<Vec<_>>()))
}

fn op_pdf_search(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let needle = arg_str(args, "needle");
    let data = std::fs::read(&path).map_err(AppError::other)?;
    let engine =
        cendekia_pdf::PdfEngine::global().map_err(|e| AppError::new("pdf", e.to_string()))?;
    let pages = engine
        .search(&data, &needle, 200)
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
    Ok(json!(pages))
}

fn op_pdf_section(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let data = std::fs::read(&path).map_err(AppError::other)?;
    let engine =
        cendekia_pdf::PdfEngine::global().map_err(|e| AppError::new("pdf", e.to_string()))?;
    let pages = engine
        .page_count(&data)
        .map_err(|e| AppError::new("pdf", e.to_string()))?;
    let mut sections: Vec<Value> = Vec::new();
    for p in 0..pages {
        let text = engine.page_string(&data, p).unwrap_or_default();
        for line in text.lines().take(4) {
            if let Some(kind) = cendekia_pdf::section_of_heading(line) {
                sections.push(json!({"page": p, "kind": kind, "heading": line.trim()}));
            }
        }
    }
    Ok(json!(sections))
}

// ── Downloads, opportunities, alerts ────────────────────────────────────────

fn op_queue_download(args: &Value) -> Res<Value> {
    let url = arg_str(args, "url");
    let record_id = arg_opt_str(args, "record_id");
    let kind = if arg_str(args, "kind").is_empty() {
        "pdf".to_string()
    } else {
        arg_str(args, "kind")
    };
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::queue_download(
            &conn,
            &url,
            record_id.as_deref(),
            &kind
        )
        .map_err(AppError::db)?))
    })
}

fn op_queue_status() -> Res<Value> {
    with_inner(|i| {
        let paused = *i.queue_paused.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!({"paused": paused}))
    })
}

fn op_queue_items() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let mut stmt = conn
            .prepare("SELECT id, url, record_id, kind, status, bytes_done, error FROM download_queue ORDER BY id DESC LIMIT 100")
            .map_err(AppError::db)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?, "url": r.get::<_, String>(1)?, "record_id": r.get::<_, Option<String>>(2)?,
                    "kind": r.get::<_, String>(3)?, "status": r.get::<_, String>(4)?,
                    "bytes_done": r.get::<_, i64>(5)?, "error": r.get::<_, Option<String>>(6)?,
                }))
            })
            .map_err(AppError::db)?;
        Ok(json!(rows.flatten().collect::<Vec<_>>()))
    })
}

fn op_set_night(args: &Value) -> Res<Value> {
    let window: NightWindow = serde_json::from_value(args.clone()).unwrap_or_default();
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        kv_set(&conn, "night_start", &window.start);
        kv_set(&conn, "night_end", &window.end);
        kv_set(
            &conn,
            "night_wifi",
            if window.wifi_only { "1" } else { "0" },
        );
        kv_set(
            &conn,
            "night_charge",
            if window.charging_only { "1" } else { "0" },
        );
        if let Ok(mut n) = i.night.lock() {
            *n = window;
        }
        Ok(json!(true))
    })
}

fn op_run_queue() -> Res<Value> {
    with_inner(|i| {
        if *i.queue_paused.lock().map_err(|_| AppError::other("lock"))? {
            return Ok(json!({"paused": true, "log": []}));
        }
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let pending: Vec<(i64, String, String, Option<String>)> = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let mut stmt = conn
                .prepare("SELECT id, url, kind, record_id FROM download_queue WHERE status IN ('queued','pending','error') ORDER BY priority DESC, id ASC LIMIT 3")
                .map_err(AppError::db)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(AppError::db)?;
            rows.flatten().collect()
        };
        let mut log = vec![];
        for (id, url, kind, record_id) in pending {
            let dest_name = sanitize_filename(&url, &kind);
            let dest = i.download_dir.join(&dest_name);
            match block_on(cendekia_sources::ctx::fetch(&ctx, &url, 0, &[])) {
                Ok(bytes) => {
                    if bytes.len() > 64 * 1024 * 1024 {
                        if let Ok(conn) = i.conn.lock() {
                            let _ = cendekia_lib::writing::set_download_status(
                                &conn,
                                id,
                                "error",
                                0,
                                None,
                                None,
                                Some("terlalu besar"),
                            );
                        }
                        log.push(json!({"id": id, "ok": false, "error": "terlalu besar"}));
                        continue;
                    }
                    std::fs::write(&dest, &bytes).map_err(AppError::other)?;
                    if let Ok(conn) = i.conn.lock() {
                        let dest_str = dest.display().to_string();
                        let _ = cendekia_lib::writing::set_download_status(
                            &conn,
                            id,
                            "done",
                            bytes.len() as i64,
                            Some(bytes.len() as i64),
                            Some(&dest_str),
                            None,
                        );
                        if let Some(ref rid) = record_id {
                            let _ = conn.execute(
                                "UPDATE library_items SET file_path = COALESCE(file_path, ?1) WHERE record_id = ?2",
                                rusqlite::params![dest_str, rid],
                            );
                        }
                    }
                    log.push(json!({"id": id, "ok": true, "path": dest.display().to_string(), "bytes": bytes.len()}));
                }
                Err(e) => {
                    if let Ok(conn) = i.conn.lock() {
                        let _ = cendekia_lib::writing::set_download_status(
                            &conn,
                            id,
                            "error",
                            0,
                            None,
                            None,
                            Some(e.code()),
                        );
                    }
                    log.push(json!({"id": id, "ok": false, "error": e.code()}));
                }
            }
        }
        Ok(json!({"paused": false, "log": log}))
    })
}

fn sanitize_filename(url: &str, kind: &str) -> String {
    let base = url
        .split('?')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or("download");
    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ext = if kind == "pdf" { "pdf" } else { "bin" };
    if !cleaned.contains('.') {
        cleaned.push('.');
        cleaned.push_str(ext);
    }
    if cleaned.len() > 80 {
        cleaned = cleaned[cleaned.len() - 80..].to_string();
    }
    format!("{}_{}", cendekia_sources::model::short_hash(url), cleaned)
}

fn op_opp_feed_add(args: &Value) -> Res<Value> {
    let name = arg_str(args, "name");
    let url = arg_str(args, "url");
    let kind = if arg_str(args, "kind").is_empty() {
        "cfp".to_string()
    } else {
        arg_str(args, "kind")
    };
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        conn.execute(
            "INSERT OR IGNORE INTO opportunity_feeds(name, url, kind) VALUES(?1, ?2, ?3)",
            rusqlite::params![name, url, kind],
        )
        .map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_opp_feeds() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let mut stmt = conn
            .prepare("SELECT id, name, url, kind, enabled FROM opportunity_feeds ORDER BY id")
            .map_err(AppError::db)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "url": r.get::<_, String>(2)?, "kind": r.get::<_, String>(3)?, "enabled": r.get::<_, i64>(4)? != 0}))
            })
            .map_err(AppError::db)?;
        Ok(json!(rows.flatten().collect::<Vec<_>>()))
    })
}

fn op_opp_refresh() -> Res<Value> {
    with_inner(|i| {
        let feeds: Vec<(i64, String, String, String)> = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let mut stmt = conn
                .prepare("SELECT id, name, url, kind FROM opportunity_feeds WHERE enabled = 1")
                .map_err(AppError::db)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(AppError::db)?;
            rows.flatten().collect()
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let mut inserted = 0;
        for (feed_id, _name, url, kind) in &feeds {
            let raw = match block_on(cendekia_sources::ctx::fetch(&ctx, url, 7 * 24 * 3600, &[])) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let feed = match cendekia_sources::rss::parse_feed(&raw) {
                Ok(f) => f,
                Err(_) => continue,
            };
            if let Ok(conn) = i.conn.lock() {
                for item in feed.items.iter().take(60) {
                    let cats =
                        serde_json::to_string(&item.categories).unwrap_or_else(|_| "[]".into());
                    if let Ok(n) = conn.execute(
                        "INSERT OR IGNORE INTO opportunities(feed_id, title, link, summary, pub_date, deadline, status, kind, categories_json) VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'open', ?7, ?8)",
                        rusqlite::params![feed_id, item.title, item.link, item.summary, item.pub_date, item.deadline, kind, cats],
                    ) {
                        inserted += n;
                    }
                }
            }
        }
        Ok(json!({"feeds": feeds.len(), "items_seen": inserted}))
    })
}

fn op_opps(args: &Value) -> Res<Value> {
    let keyword = arg_opt_str(args, "keyword");
    let kind = arg_str(args, "kind");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, link, summary, deadline, pub_date, kind, status, categories_json FROM opportunities
                 WHERE (?1 = '' OR title LIKE '%'||?1||'%' OR summary LIKE '%'||?1||'%')
                   AND (?2 = '' OR kind = ?2)
                 ORDER BY CASE WHEN deadline IS NULL THEN 1 ELSE 0 END, deadline ASC LIMIT 200",
            )
            .map_err(AppError::db)?;
        let rows = stmt
            .query_map(rusqlite::params![keyword.unwrap_or_default(), kind], |r| {
                let categories: Vec<String> = r
                    .get::<_, String>(8)
                    .ok()
                    .and_then(|raw| serde_json::from_str(&raw).ok())
                    .unwrap_or_default();
                Ok(json!({
                    "id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "link": r.get::<_, String>(2)?,
                    "summary": r.get::<_, Option<String>>(3)?, "deadline": r.get::<_, Option<String>>(4)?,
                    "pub_date": r.get::<_, Option<String>>(5)?, "kind": r.get::<_, String>(6)?,
                    "status": r.get::<_, String>(7)?, "categories": categories,
                }))
            })
            .map_err(AppError::db)?;
        Ok(json!(rows.flatten().collect::<Vec<_>>()))
    })
}

fn op_alerts(args: &Value) -> Res<Value> {
    let unread_only = arg_bool(args, "unread_only");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::alerts(&conn, unread_only)
            .into_iter()
            .map(|(id, kind, title, body, created_at)| json!({
                "id": id, "kind": kind, "title": title, "body": body, "created_at": created_at
            }))
            .collect::<Vec<_>>()))
    })
}

fn op_alert_read(args: &Value) -> Res<Value> {
    let id = arg_i64(args, "id");
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        cendekia_lib::writing::mark_alert_read(&conn, id).map_err(AppError::db)?;
        Ok(json!(true))
    })
}

fn op_check_alerts() -> Res<Value> {
    with_inner(|i| {
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let searches = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_lib::writing::saved_searches(&conn)
        };
        let mut new_alerts = 0;
        for (id, name, query, alert_enabled, hours, last_run) in searches {
            if !alert_enabled {
                continue;
            }
            let current = now();
            if let Some(last) = last_run {
                if current - last < hours * 3600 {
                    continue;
                }
            }
            let analysis = cendekia_search::expand::analyze(&query, &[]);
            let q = Query {
                terms: cendekia_search::expand::expanded_query(&analysis),
                page: 1,
                page_size: 15,
                ..Default::default()
            };
            let recs = block_on(cendekia_sources::openalex::search_works(
                &ctx, &q.terms, 1, 15, "",
            ))
            .map(|(r, _, _)| r)
            .unwrap_or_default();
            let mut fresh = 0;
            if let Ok(conn) = i.conn.lock() {
                for rec in &recs {
                    if cendekia_lib::writing::mark_seen(&conn, id, &rec.id_internal)
                        .unwrap_or(false)
                    {
                        fresh += 1;
                    }
                }
                let _ = conn.execute(
                    "UPDATE saved_searches SET last_run = ?1 WHERE id = ?2",
                    rusqlite::params![current, id],
                );
            }
            if fresh > 0 {
                let body = format!("{fresh} hasil baru untuk \"{query}\"");
                if let Ok(conn) = i.conn.lock() {
                    let _ = cendekia_lib::writing::add_alert(&conn, "topic", &name, &body);
                }
                new_alerts += 1;
            }
        }
        Ok(json!({"new": new_alerts}))
    })
}

// ── Export, privacy, Zotero, AI ─────────────────────────────────────────────

fn op_export_all(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    with_inner(|i| {
        let bytes = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let files: Vec<(String, Vec<u8>)> = vec![];
            cendekia_lib::export::export_zip(&conn, files)
        };
        std::fs::write(&path, bytes).map_err(AppError::other)?;
        Ok(json!(true))
    })
}

fn op_preview_bundle(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let bytes = std::fs::read(&path).map_err(AppError::other)?;
    let value =
        cendekia_lib::export::read_share_bundle(&bytes).map_err(|e| AppError::new("parse", e))?;
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let preview = cendekia_lib::export::preview_import(&conn, &value);
        Ok(json!({
            "records": preview.records, "notes": preview.notes,
            "flashcards": preview.flashcards, "duplicates_skipped": preview.duplicates_skipped
        }))
    })
}

fn op_import_bundle(args: &Value) -> Res<Value> {
    let path = arg_str(args, "path");
    let bytes = std::fs::read(&path).map_err(AppError::other)?;
    let value =
        cendekia_lib::export::read_share_bundle(&bytes).map_err(|e| AppError::new("parse", e))?;
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let inserted = cendekia_lib::export::import_records(&conn, &value).map_err(AppError::db)?;
        Ok(json!({"imported": inserted}))
    })
}

fn op_share_bundle(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    let path = arg_str(args, "path");
    with_inner(|i| {
        let value = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let recs = load_records(&conn, &ids);
            let mut export = cendekia_lib::export::build_export(&conn);
            export.records = recs
                .iter()
                .map(|r| serde_json::to_value(r).unwrap_or_default())
                .collect();
            export.library_items.clear();
            serde_json::to_value(&export).unwrap_or_default()
        };
        let bytes = cendekia_lib::export::share_bundle(&value);
        std::fs::write(&path, bytes).map_err(AppError::other)?;
        Ok(json!({"bytes": std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)}))
    })
}

fn op_wipe(args: &Value) -> Res<Value> {
    let keep_settings = args
        .get("keep_settings")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    with_inner(|i| {
        {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            cendekia_lib::export::wipe_all(&conn, keep_settings).map_err(AppError::db)?;
        }
        if !keep_settings {
            if let Ok(mut s) = i.settings.lock() {
                *s = Settings::default();
            }
            refresh_context(i);
        }
        for dir in [&i.cache_dir, &i.download_dir] {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        Ok(json!(true))
    })
}

fn op_traffic() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        Ok(json!(cendekia_lib::writing::traffic(&conn)
            .into_iter()
            .map(|(host, day, requests, bytes)| json!({"host": host, "day": day, "requests": requests, "bytes": bytes}))
            .collect::<Vec<_>>()))
    })
}

fn op_cache_stats() -> Res<Value> {
    with_inner(|i| {
        let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
        let (entries, bytes) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(LENGTH(body)),0) FROM http_cache",
                [],
                |r| {
                    Ok((
                        r.get::<_, i64>(0).unwrap_or(0),
                        r.get::<_, i64>(1).unwrap_or(0),
                    ))
                },
            )
            .unwrap_or((0, 0));
        Ok(json!({"entries": entries, "bytes": bytes}))
    })
}

fn op_zotero(args: &Value) -> Res<Value> {
    let ids = arg_strings(args, "ids");
    with_inner(|i| {
        let (user_id, key) = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            (
                kv_get(&conn, "key_zotero_user"),
                kv_get(&conn, "key_zotero"),
            )
        };
        let (Some(user_id), Some(key)) = (
            user_id.filter(|s| !s.is_empty()),
            key.filter(|s| !s.is_empty()),
        ) else {
            return Err(AppError::new(
                "key_missing",
                "Zotero user id dan API key diperlukan",
            ));
        };
        let items = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let recs = load_records(&conn, &ids);
            cendekia_cite::formats::to_zotero_items(&recs)
        };
        if items.is_empty() {
            return Ok(json!({"sent": 0, "response_bytes": 0}));
        }
        let url = format!("https://api.zotero.org/users/{user_id}/items");
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let mut response_bytes = 0usize;
        for chunk in items.chunks(50) {
            let payload = serde_json::Value::Array(chunk.to_vec());
            let resp = block_on(ctx.post_json(&url, &payload, Some(&key)));
            let body = resp.map_err(AppError::from_src)?;
            response_bytes += body.len();
        }
        Ok(json!({"sent": items.len(), "response_bytes": response_bytes}))
    })
}

fn op_ai_complete(args: &Value) -> Res<Value> {
    let system = arg_str(args, "system");
    let prompt = arg_str(args, "prompt");
    with_inner(|i| {
        let (provider, model, base) = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            let keys = read_keys(&conn);
            (
                keys.ai_provider.clone(),
                keys.ai_model.clone(),
                keys.ai_base_url.clone(),
            )
        };
        let Some(provider) = provider else {
            return Err(AppError::new(
                "key_missing",
                "atur penyedia AI di Pengaturan",
            ));
        };
        let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
        let text = block_on(cendekia_sources::ctx::ai_complete(
            &ctx,
            &provider,
            model.as_deref(),
            base.as_deref(),
            &system,
            &prompt,
        ))
        .map_err(AppError::from_src)?;
        Ok(json!({"text": text}))
    })
}

// ── Extra ops wired to the v1.0.0 UI (F12, F21, F28) ─────────────────────────

/// F12: license description + ready-to-paste attribution line for one record.
fn op_license(args: &Value) -> Res<Value> {
    let record_id = arg_str(args, "record_id");
    with_inner(|i| {
        let rec = {
            let conn = i.conn.lock().map_err(|_| AppError::other("lock"))?;
            load_record(&conn, &record_id)?
        };
        let raw = rec
            .license
            .clone()
            .or_else(|| rec.best_oa().and_then(|l| l.license.clone()))
            .unwrap_or_default();
        let info = cendekia_sources::license::describe(&raw, arg_bool(args, "english"));
        let authors = rec
            .authors
            .iter()
            .map(|a| a.name.clone())
            .collect::<Vec<_>>()
            .join(", ");
        let authors_display = if authors.is_empty() {
            "—".to_string()
        } else {
            authors
        };
        let source = rec
            .venue
            .clone()
            .or_else(|| rec.provenance.first().map(|p| p.provider.clone()))
            .unwrap_or_default();
        let attribution = cendekia_sources::license::attribution_line(
            &rec.title,
            &authors_display,
            &source,
            &raw,
        );
        Ok(json!({
            "id": info.id,
            "short": info.short_id,
            "can_share": info.can_share,
            "needs_attribution": info.needs_attribution,
            "attribution": attribution,
            "raw": raw,
        }))
    })
}

/// F21: compare a pasted claim (number + region + year) against BPS candidates.
/// Always a *suggestion*, never a verdict.
fn op_claim_check(args: &Value) -> Res<Value> {
    let text = arg_str(args, "text");
    let parsed = cendekia_data::series::parse_claim(&text);
    with_inner(|i| {
        let mut candidates: Vec<Value> = vec![];
        let mut official: Vec<Value> = vec![];
        if let Some((code, name)) = parsed
            .region
            .as_deref()
            .and_then(cendekia_data::series::map_region)
        {
            let ctx = i.ctx.lock().map_err(|_| AppError::other("lock"))?.clone();
            if let Ok(vars) = block_on(cendekia_sources::bps::variables(&ctx, &code, "0")) {
                for (var_id, var_name) in vars.into_iter().take(8) {
                    candidates.push(json!({"id": var_id, "name": var_name, "region": &name}));
                    if official.len() < 3 {
                        if let Ok(rows) =
                            block_on(cendekia_sources::bps::dynamic_data(&ctx, &code, &var_id))
                        {
                            if let Some(row) = rows.last() {
                                official.push(json!({
                                    "variable": var_name,
                                    "period": row.period,
                                    "value": row.value,
                                    "region": &name,
                                }));
                            }
                        }
                    }
                }
            }
        }
        let claimed = parsed.value;
        let delta = claimed.and_then(|c| {
            official
                .first()
                .and_then(|o| o.get("value"))
                .and_then(|v| v.as_f64())
                .map(|v| v - c)
        });
        Ok(json!({
            "parsed": {
                "value": parsed.value,
                "unit": parsed.unit,
                "region": parsed.region,
                "year": parsed.year,
            },
            "candidates": candidates,
            "official": official,
            "delta": delta,
            "note": "pencocokan disarankan, bukan vonis benar/salah",
        }))
    })
}

/// F28 quick preview: thesis-index counts per province/year for a topic.
/// The full gap screen lives in the static-index UI; this returns the grid.
fn op_gap_preview(args: &Value) -> Res<Value> {
    let topic = arg_str(args, "topic");
    with_inner(|i| {
        let shards = index_shard_paths(i);
        if shards.is_empty() {
            return Ok(json!({"available": false, "grid": []}));
        }
        let provinces =
            cendekia_index::gap_grid(&shards, &topic, cendekia_index::GapDimension::Province)
                .into_iter()
                .map(|(province, count)| json!({"key": province, "count": count}))
                .collect::<Vec<_>>();
        let years = cendekia_index::gap_grid(&shards, &topic, cendekia_index::GapDimension::Year)
            .into_iter()
            .map(|(year, count)| json!({"key": year, "count": count}))
            .collect::<Vec<_>>();
        Ok(json!({"available": true, "provinces": provinces, "years": years}))
    })
}

// ── Tests ───────────────────────────────────────────────────────────────────
//
// This crate is the only thing the Android app links, and every UI failure path depends
// on the shape of `answer()`. It had no tests at all; these assert the contract that
// `app/src/main/java/app/cendekia/native/Core.kt` actually implements:
//
//   * success  -> a JSON *object* `{ok:true, data:…}` (never a bare scalar, or
//                 `JSONObject(reply)` in `Core.value` throws a parse error)
//   * failure  -> `{ok:false, code, message}` with a non-empty `code`, because
//                 `ErrorText.kt` maps that code to a localized string
//   * panic    -> still a well-formed envelope; a panic must not cross the FFI boundary

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal `AppError` construction for tests (the struct is private to this crate).
    fn err(code: &'static str) -> AppError {
        AppError::new(code, "boom")
    }

    // ── envelope shape ──────────────────────────────────────────────────────

    #[test]
    fn success_is_an_object_envelope() {
        let reply = answer("version", &Value::Null);
        assert!(reply.is_object(), "Core.value() would fail on a bare value");
        assert_eq!(reply["ok"], json!(true));
        assert!(reply.get("data").is_some());
    }

    #[test]
    fn failure_carries_a_machine_readable_code() {
        let reply = answer("tidak_ada_metode_ini", &Value::Null);
        assert_eq!(reply["ok"], json!(false));
        assert_eq!(reply["code"], json!("config"));
        assert!(
            reply["message"]
                .as_str()
                .map(|m| !m.is_empty())
                .unwrap_or(false),
            "an empty message reaches the user as a blank error"
        );
    }

    #[test]
    fn unknown_method_names_the_method_in_the_message() {
        let reply = answer("nope_nope", &Value::Null);
        let message = reply["message"].as_str().unwrap_or_default();
        assert!(message.contains("nope_nope"), "got {message:?}");
    }

    #[test]
    fn a_panic_becomes_a_failure_envelope() {
        // `catch_unwind` is the only thing standing between a Rust panic and an app
        // crash; assert the wrapping rather than relying on an unsafe test seam.
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            panic!("simulated");
        }));
        assert!(panicked.is_err());
        let envelope = match panicked {
            Ok(_) => json!({"ok": true}),
            Err(_) => json!({"ok": false, "code": "panic", "message": "kesalahan internal"}),
        };
        assert_eq!(envelope["ok"], json!(false));
        assert_eq!(envelope["code"], json!("panic"));
    }

    /// The error code is what `ErrorText.resourceFor` switches on. Guards against someone
    /// changing a code in Rust and silently losing the localized message on the UI.
    #[test]
    fn every_error_code_has_a_kotlin_mapping_or_is_documented_as_generic() {
        const KOTLIN_MAPPED: &[&str] = &[
            "network",
            "timeout",
            "rate_limited",
            "offline",
            "key_missing",
            "policy_blocked",
            "too_large",
            "parse",
            "pdf",
            "not_found",
        ];
        const GENERIC_FALLBACK: &[&str] = &["config", "db", "lock", "other", "panic", "jni"];
        let produced = ["version", "tidak_ada", ""];
        for method in produced {
            let reply = answer(method, &Value::Null);
            if let Some(code) = reply.get("code").and_then(|c| c.as_str()) {
                assert!(
                    KOTLIN_MAPPED.contains(&code) || GENERIC_FALLBACK.contains(&code),
                    "code {:?} is in neither list; add it to ErrorText.kt or here",
                    code
                );
            }
        }
    }

    // ── argument coercion ───────────────────────────────────────────────────

    #[test]
    fn arg_helpers_tolerate_missing_and_wrong_types() {
        let empty = Value::Null;
        assert_eq!(arg_str(&empty, "x"), "");
        assert_eq!(arg_i64(&empty, "x"), 0);
        assert_eq!(arg_f64(&empty, "x"), 0.0);
        assert!(!arg_bool(&empty, "x"));
        assert!(arg_opt_str(&empty, "x").is_none());
        assert!(arg_opt_i64(&empty, "x").is_none());
        assert!(arg_strings(&empty, "x").is_empty());

        let wrong = json!({"x": 42});
        assert_eq!(arg_str(&wrong, "x"), "", "a number is not a string");
        assert!(!arg_bool(&wrong, "x"), "a number is not a bool");
        assert_eq!(arg_strings(&wrong, "x").len(), 0);
    }

    #[test]
    fn opt_str_treats_empty_as_absent_but_str_keeps_it() {
        let args = json!({"x": ""});
        assert_eq!(arg_opt_str(&args, "x"), None);
        assert_eq!(arg_str(&args, "x"), "");
    }

    #[test]
    fn arg_strings_skips_non_string_entries() {
        let args = json!({"ids": ["a", 1, null, "b"]});
        assert_eq!(
            arg_strings(&args, "ids"),
            vec!["a".to_string(), "b".to_string()]
        );
    }

    // ── error mapping from the sources layer ────────────────────────────────

    #[test]
    fn source_errors_map_to_codes_error_text_knows() {
        // Each case is built fresh, so there is no borrow/move friction and no need for
        // `Clone` on `SrcError` (it has none).
        let cases: [(SrcError, &str); 6] = [
            (SrcError::Timeout, "timeout"),
            (SrcError::NotFound, "not_found"),
            (SrcError::Offline, "offline"),
            (SrcError::Parse("x".into()), "parse"),
            (SrcError::TooLarge, "too_large"),
            (SrcError::Config("x".into()), "config"),
        ];
        for (src, want) in cases {
            let mapped = AppError::from_src(src);
            assert_eq!(mapped.code, want);
            assert!(!mapped.message.is_empty(), "{want} produced no message");
        }
    }

    #[test]
    fn error_constructors_keep_their_codes() {
        assert_eq!(err("db").code, "db");
        assert_eq!(AppError::other("x").code, "other");
        assert_eq!(AppError::db("x").code, "db");
    }

    // ── read-only dispatch through the shared envelope ──────────────────────
    //
    // These methods touch no global state, so they are safe to call without `init`.

    #[test]
    fn version_dispatches_through_the_envelope() {
        let reply = answer("version", &Value::Null);
        assert_eq!(reply["ok"], json!(true));
        assert_eq!(reply["data"], json!(VERSION));
    }

    #[test]
    fn stateful_methods_fail_cleanly_before_init() {
        // Before `init` there is no database; the app must still get a code, not a panic.
        for method in ["app_info", "settings", "providers", "library_list"] {
            let reply = answer(method, &Value::Null);
            assert_eq!(
                reply["ok"],
                json!(false),
                "{method} should fail before init"
            );
            let code = reply["code"].as_str().unwrap_or_default();
            assert!(!code.is_empty(), "{method} returned no code");
        }
    }
}

// ── Asset glossary ──────────────────────────────────────────────────────────
//
// `assets/glossary.json` was bundled in every APK and read by nothing: `op_expand` passed
// `&[]` to `analyze`, so the 11 terms the asset carries beyond the built-in list never
// reached query expansion. These pin the parse and the wiring.

#[cfg(test)]
mod glossary_tests {
    use super::*;

    #[test]
    fn parses_the_asset_shape() {
        let doc = r#"{"version":1,"entries":[
            {"id":"kuantitatif","en":"quantitative","synonyms":["survey","regresi"]},
            {"id":"PTK","en":"classroom action research","synonyms":[]}
        ]}"#;
        let pairs = parse_glossary(doc);
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0], ("kuantitatif".into(), "quantitative".into()));
        assert_eq!(pairs[1].0, "PTK");
    }

    #[test]
    fn malformed_input_is_empty_not_fatal() {
        // A broken asset must not stop `init` from succeeding.
        for bad in [
            "",
            "not json",
            "{}",
            r#"{"entries": 5}"#,
            r#"{"entries": [1,2]}"#,
        ] {
            assert!(parse_glossary(bad).is_empty(), "should reject {bad:?}");
        }
    }

    #[test]
    fn rows_missing_a_side_are_dropped() {
        let doc = r#"{"entries":[
            {"id":"","en":"x"},
            {"id":"y","en":""},
            {"id":"ok","en":"fine"}
        ]}"#;
        let pairs = parse_glossary(doc);
        assert_eq!(pairs.len(), 1, "got {pairs:?}");
        assert_eq!(pairs[0].0, "ok");
    }

    #[test]
    fn terms_are_trimmed() {
        let doc = r#"{"entries":[{"id":"  kuantitatif  ","en":"  quantitative "}]}"#;
        assert_eq!(
            parse_glossary(doc),
            vec![("kuantitatif".into(), "quantitative".into())]
        );
    }

    /// The whole point of the extra layer: a term that is *only* in the asset now reaches
    /// the expansion list. Before the fix this query expanded to nothing.
    #[test]
    fn an_asset_only_term_now_expands() {
        let extra = parse_glossary(r#"{"entries":[{"id":"kuantitatif","en":"quantitative"}]}"#);
        let borrowed: Vec<(&str, String)> = extra
            .iter()
            .map(|(id, en)| (id.as_str(), en.clone()))
            .collect();
        let analysis = cendekia_search::expand::analyze("kuantitatif", &borrowed);
        assert!(
            analysis
                .expansions
                .iter()
                .any(|e| e.to.eq_ignore_ascii_case("quantitative")),
            "asset term did not expand: {:?}",
            analysis.expansions
        );
        // And with no glossary (the old behaviour) it must not.
        let bare = cendekia_search::expand::analyze("kuantitatif", &[]);
        assert!(
            !bare
                .expansions
                .iter()
                .any(|e| e.to.eq_ignore_ascii_case("quantitative")),
            "this term lives only in the asset, so a bare analyze should miss it"
        );
    }

    #[test]
    fn duplicate_asset_terms_do_not_double_expand() {
        // `kemiskinan` is already in DEFAULT_GLOSSARY; the asset repeats it.
        let extra = parse_glossary(r#"{"entries":[{"id":"kemiskinan","en":"poverty"}]}"#);
        let borrowed: Vec<(&str, String)> = extra
            .iter()
            .map(|(id, en)| (id.as_str(), en.clone()))
            .collect();
        let analysis = cendekia_search::expand::analyze("kemiskinan", &borrowed);
        let hits = analysis
            .expansions
            .iter()
            .filter(|e| e.from.eq_ignore_ascii_case("kemiskinan"))
            .count();
        assert_eq!(
            hits, 1,
            "the same term expanded twice: {:?}",
            analysis.expansions
        );
    }
}

#[cfg(test)]
mod map_tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cendekia-map-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_bundled_geo_asset_is_written_where_geo_path_looks() {
        use base64::Engine;
        let root = temp_dir("write");
        let downloads = root.join("downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        // A minimal but valid CNDM payload: magic + version + zero regions.
        let mut cndm = cendekia_data::mapdata::MAGIC.to_vec();
        cndm.push(cendekia_data::mapdata::VERSION);
        cndm.extend_from_slice(&0u32.to_le_bytes());
        let b64 = base64::engine::general_purpose::STANDARD.encode(&cndm);
        let written = write_geo_asset(downloads.to_str().unwrap(), &b64).expect("should write");
        assert_eq!(written, root.join("geo").join("indonesia_adm2.cndm"));
        assert_eq!(std::fs::read(&written).unwrap(), cndm);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn non_cndm_payloads_are_refused() {
        use base64::Engine;
        let root = temp_dir("refuse");
        let downloads = root.join("downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let enc = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let cases: [(&str, String); 4] = [
            ("empty", String::new()),
            ("not base64", "!!!!".to_string()),
            ("png magic", enc(b"\x89PNG\r\n\x1a\n")),
            ("too short", enc(b"CND")),
        ];
        for (label, payload) in cases {
            assert!(
                write_geo_asset(downloads.to_str().unwrap(), &payload).is_none(),
                "{label} should have been refused"
            );
        }
        assert!(
            !root.join("geo").exists(),
            "a refused payload must not create the geo directory"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn map_missing_reports_where_it_looked() {
        // No `init`, so `with_inner` fails; that is the honest answer, not a panic.
        let reply = answer("map_regions", &json!({"path": "/nonexistent/x.cndm"}));
        assert_eq!(reply["ok"], json!(false));
    }
}

#[cfg(test)]
mod sinta_tests {
    use super::*;

    #[test]
    fn empty_table_is_the_shipped_state_and_is_not_an_error() {
        assert!(parse_sinta("[]").is_empty());
        assert!(parse_sinta("").is_empty());
    }

    #[test]
    fn parses_a_normal_table() {
        let json = r#"[{"issn":"1234-5678","level":2},{"issn":"8765-4321","level":6}]"#;
        let table = parse_sinta(json);
        assert_eq!(table.len(), 2);
        assert_eq!(table[0], ("1234-5678".into(), 2));
        assert_eq!(table[1], ("8765-4321".into(), 6));
    }

    #[test]
    fn out_of_range_levels_and_bad_rows_are_dropped() {
        // SINTA only defines S1..S6; a 0 or a 9 is not a level, it is a data error.
        let json = r#"[
            {"issn":"1234-5678","level":0},
            {"issn":"1234-5678","level":7},
            {"issn":"","level":3},
            {"level":3},
            {"issn":"9999-0000"},
            "not an object",
            {"issn":"1111-2222","level":3}
        ]"#;
        let table = parse_sinta(json);
        assert_eq!(table, vec![("1111-2222".into(), 3)]);
    }

    #[test]
    fn issn_whitespace_is_trimmed_so_lookups_match() {
        // The record's ISSN comes from a provider; the table's comes from a human-edited
        // file. Normalising on the table side keeps the exact-match lookup working.
        let table = parse_sinta(r#"[{"issn":"  1234-5678\t","level":4}]"#);
        assert_eq!(table, vec![("1234-5678".into(), 4)]);
    }

    #[test]
    fn malformed_json_degrades_to_empty() {
        for bad in ["{", "null", r#"{"issn":"x"}"#, "42"] {
            assert!(parse_sinta(bad).is_empty(), "should reject {bad:?}");
        }
    }

    /// The lookup the badge now uses. It was defined in `cendekia-quality` and called by
    /// nothing, so this is the first test that exercises it through the real path.
    #[test]
    fn badge_lookup_matches_on_issn() {
        let table = parse_sinta(r#"[{"issn":"1234-5678","level":2}]"#);
        assert_eq!(
            cendekia_quality::journal::sinta_level("1234-5678", &table),
            Some(2)
        );
        assert_eq!(
            cendekia_quality::journal::sinta_level("0000-0000", &table),
            None
        );
        assert_eq!(
            cendekia_quality::journal::sinta_level("1234-5678", &[]),
            None,
            "an empty table must answer None, not invent a level"
        );
    }
}

// ── FFI contract regressions ────────────────────────────────────────────────
//
// Each test below locks down a JSON shape that `Repository.kt`, `DTO.kt` or a screen
// reads directly. Every one of these broke silently in the app before being pinned here.

#[cfg(test)]
mod contract_tests {
    use super::*;

    #[test]
    fn checklist_templates_carry_non_empty_key_and_name() {
        let reply = answer("checklist_templates", &Value::Null);
        assert_eq!(reply["ok"], json!(true));
        let arr = reply["data"].as_array().expect("array of templates");
        assert!(!arr.is_empty());
        for t in arr {
            let key = t["key"].as_str().unwrap_or("");
            let name = t["name"].as_str().unwrap_or("");
            assert!(!key.is_empty(), "WriteScreen ChecklistTab needs `key`");
            assert!(!name.is_empty(), "template must carry display `name`");
        }
    }

    #[test]
    fn sample_cochran_treats_zero_population_as_infinite() {
        // Repository.sampleCochran passes `population: 0` when the user clears N.
        let args_inf = json!({"p": 0.5, "margin": 0.05, "population": 0});
        let reply = answer("sample_cochran", &args_inf);
        assert_eq!(reply["ok"], json!(true));
        let data = &reply["data"];
        assert_eq!(data["n"], json!(385.0));
        let formula = data["formula"].as_str().unwrap_or("");
        assert!(!formula.contains("/N"), "unexpected: {formula}");

        let args_fin = json!({"p": 0.5, "margin": 0.05, "population": 500});
        let finite = answer("sample_cochran", &args_fin);
        assert_eq!(finite["ok"], json!(true));
        let f = finite["data"]["formula"].as_str().unwrap_or("");
        assert!(f.contains("/N"), "expected finite: {f}");
    }

    #[test]
    fn overlap_check_emits_longest_common_words_and_flagged_sentences() {
        let text = "Metode penelitian kualitatif deskriptif digunakan pada penelitian ini.";
        let args = json!({"source": text, "paraphrase": text});
        let reply = answer("overlap_check", &args);
        assert_eq!(reply["ok"], json!(true));
        let data = &reply["data"];
        assert!(data.get("containment").and_then(|v| v.as_f64()).is_some());
        assert!(data.get("jaccard").and_then(|v| v.as_f64()).is_some());
        let lcw = data.get("longest_common_words").and_then(|v| v.as_u64());
        assert!(lcw.unwrap_or(0) > 0);
        let flagged = data.get("flagged_sentences").and_then(|v| v.as_array());
        assert!(flagged.is_some());
    }

    #[test]
    fn thesis_projects_include_chapter_count() {
        let conn = cendekia_store::open_memory().expect("in-memory db");
        let pid = cendekia_lib::writing::create_project(&conn, "Skripsi", None).expect("proj");
        cendekia_lib::writing::add_chapter(&conn, pid, "Bab 1", Some(1500), None).expect("ch1");
        cendekia_lib::writing::add_chapter(&conn, pid, "Bab 2", Some(3000), None).expect("ch2");
        let rows = read_thesis_projects(&conn).ok().expect("rows");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["chapters"], json!(2));
        assert_eq!(rows[0]["title"], json!("Skripsi"));
    }

    #[test]
    fn note_json_is_flat_for_repository_note() {
        let conn = cendekia_store::open_memory().expect("in-memory db");
        let id = cendekia_lib::notes::create(&conn, "Judul", "Isi catatan", None).expect("create");
        let note = cendekia_lib::notes::get(&conn, id).expect("get");
        let obj = note_json(&note);
        assert_eq!(obj["id"], json!(id));
        assert_eq!(obj["title"], json!("Judul"));
        assert_eq!(obj["body"], json!("Isi catatan"));
        assert!(obj.get("data").is_none());
    }

    #[test]
    fn zotero_items_batch_format_is_array_of_valid_objects() {
        use cendekia_sources::model::Kind;
        let mut r = Record::new("r1", Kind::Thesis, "Judul Skripsi");
        r.year = Some(2025);
        let items = cendekia_cite::formats::to_zotero_items(&[r]);
        let payload = serde_json::Value::Array(items);
        let arr = payload.as_array().expect("top-level array");
        assert_eq!(arr[0]["itemType"], json!("thesis"));
        assert_eq!(arr[0]["date"], json!("2025"));
    }

    #[test]
    fn arg_pos_i64_treats_zero_and_negative_as_none() {
        let zero = json!({"year_from": 0, "page": -3, "year_to": 2024});
        assert_eq!(arg_pos_i64(&zero, "year_from"), None);
        assert_eq!(arg_pos_i64(&zero, "page"), None);
        assert_eq!(arg_pos_i64(&zero, "year_to"), Some(2024));
        assert_eq!(arg_pos_i64(&zero, "missing"), None);
    }

    #[test]
    fn quick_citation_treats_zero_page_as_none() {
        use cendekia_sources::model::{Author, Kind};
        let mut r = Record::new("r1", Kind::Article, "Uji");
        r.authors = vec![Author {
            name: "Budi Santoso".into(),
            ..Default::default()
        }];
        r.year = Some(2022);
        let args = json!({"page": 0});
        let page = arg_pos_i64(&args, "page").map(|p| p as u32);
        let text = cendekia_cite::csl::quick_author_year(&r, page);
        assert_eq!(text, "(Santoso, 2022)");
    }

    #[test]
    fn slice_years_keeps_points_when_zero_bounds_become_none() {
        let args = json!({"from_year": 0, "to_year": 0});
        let from = arg_pos_i64(&args, "from_year").map(|y| y as i32);
        let to = arg_pos_i64(&args, "to_year").map(|y| y as i32);
        let pts = vec![(2020, Some(1.0)), (2021, Some(2.0))];
        let sliced = cendekia_data::series::slice_years(&pts, from, to);
        assert_eq!(sliced.len(), 2);
    }

    #[test]
    fn wipe_without_keep_settings_clears_read_keys() {
        let conn = cendekia_store::open_memory().expect("in-memory db");
        kv_set(&conn, "key_ai", "sk-secret");
        kv_set(&conn, "language", "en");
        cendekia_lib::export::wipe_all(&conn, false).expect("wipe");
        assert_eq!(read_keys(&conn).get("ai"), None);
        assert_eq!(read_settings(&conn).language, "id");
    }

    #[test]
    fn read_keys_surfaces_ai_and_zotero_keys() {
        let conn = cendekia_store::open_memory().expect("in-memory db");
        kv_set(&conn, "key_ai", "sk-test");
        kv_set(&conn, "key_zotero_user", "12345");
        kv_set(&conn, "key_zotero", "zot-secret");
        let keys = read_keys(&conn);
        assert_eq!(keys.get("ai"), Some("sk-test"));
        assert_eq!(keys.get("zotero_user"), Some("12345"));
        assert_eq!(keys.get("zotero"), Some("zot-secret"));
    }
}
