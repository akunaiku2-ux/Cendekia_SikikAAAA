//! Personal library and writing workspace. All functions take a `&Connection` so the
//! FFI layer owns the single connection; SQL lives here, not in Kotlin.

pub mod checklists;
pub mod export;
pub mod flashcards;
pub mod library;
pub mod matrix;
pub mod notes;
pub mod records;
pub mod writing;
