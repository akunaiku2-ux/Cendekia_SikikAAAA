//! The search engine: query analysis, cross-language expansion, provider fan-out with
//! streaming statuses, deduplication, and fusion ranking.

pub mod dedup;
pub mod expand;
pub mod fanout;
pub mod ranking;
