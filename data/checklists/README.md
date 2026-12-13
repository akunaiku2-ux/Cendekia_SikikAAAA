# Checklist templates (F51)

One JSON file per template, mirrored from `core/cendekia-lib/src/checklists.rs` so the
content has provenance and can be edited without touching Rust. The app instantiates a
template into the `checklists` table; progress is per item.

Fields: `slug`, `title`, `note` (the "general — adapt to your campus/journal" disclaimer),
`items` (ordered strings). Regenerate from the Rust table with:

    python3 -c "…" # see commit history; or edit both sides together
