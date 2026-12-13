//! Personal library and writing workspace. All functions take a `&Connection` so the
//! FFI layer owns the single connection; SQL lives here, not in Kotlin.

pub mod records;
pub mod library;
pub mod notes;
pub mod flashcards;
pub mod matrix;
pub mod writing;
pub mod checklists;
pub mod export;
