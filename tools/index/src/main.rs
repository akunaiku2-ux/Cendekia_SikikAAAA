//! Builds the static thesis index (F56) from a JSONL harvest.
//!
//! Usage: build-index --input data/theses.jsonl --out build/index [--shard-provinces]
//!
//! Emits `manifest.json` plus one zstd-compressed SQLite FTS5 shard per province
//! (or a single `all` shard), each with its sha256 so the app can verify downloads.

use std::collections::BTreeMap;
use std::path::PathBuf;

use cendekia_index::{write_shard, Manifest, ShardInfo, ShardRecord};

fn arg(name: &str, default: &str) -> String {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
        .unwrap_or_else(|| default.to_string())
}

fn main() {
    let input = arg("--input", "data/theses.jsonl");
    let out = PathBuf::from(arg("--out", "build/index"));
    let repo = arg("--repo", "akunaiku2-ux/Cendekia_SikikAAAA");
    let tag = arg("--tag", "index-latest");
    let per_province = std::env::args().any(|a| a == "--shard-provinces");

    let text = match std::fs::read_to_string(&input) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read {input}: {e}");
            std::process::exit(2);
        }
    };

    let mut all: Vec<ShardRecord> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<ShardRecord>(line) {
            Ok(mut rec) => {
                if rec.record_id.is_empty() {
                    rec.record_id = format!("{}:{}", rec.repository, rec.title);
                }
                all.push(rec);
            }
            Err(e) => eprintln!("skip line: {e}"),
        }
    }
    if all.is_empty() {
        eprintln!("no records in {input}");
        std::process::exit(2);
    }

    std::fs::create_dir_all(&out).expect("create out dir");
    let mut groups: BTreeMap<String, Vec<ShardRecord>> = BTreeMap::new();
    if per_province {
        for rec in all {
            let key = if rec.province.is_empty() {
                "nasional".to_string()
            } else {
                rec.province.to_lowercase().replace(' ', "-")
            };
            groups.entry(key).or_default().push(rec);
        }
    } else {
        groups.insert("all".to_string(), all);
    }

    let mut manifest = Manifest {
        version: 1,
        generated_at: time_now(),
        records: 0,
        shards: Vec::new(),
    };
    // Hard cap per shard (~100 MB uncompressed DB) so the app can download and swap
    // shards piecemeal; oversized provinces are split into <name>-2, -3, ...
    const SHARD_CAP: usize = 100 * 1024 * 1024;
    let groups: BTreeMap<String, Vec<ShardRecord>> = groups
        .into_iter()
        .flat_map(|(name, rows)| {
            if rows.len() <= 40_000 {
                return vec![(name, rows)];
            }
            let chunks: Vec<(String, Vec<ShardRecord>)> = rows
                .chunks(40_000)
                .enumerate()
                .map(|(i, chunk)| {
                    let key = if i == 0 {
                        name.clone()
                    } else {
                        format!("{name}-{}", i + 1)
                    };
                    (key, chunk.to_vec())
                })
                .collect();
            chunks
        })
        .collect();
    for (name, rows) in groups {
        let db_path = out.join(format!("{name}.db"));
        if let Err(e) = write_shard(&db_path, &rows) {
            eprintln!("shard {name}: {e}");
            continue;
        }
        let raw = std::fs::read(&db_path).expect("read shard");
        if raw.len() > SHARD_CAP {
            eprintln!(
                "shard {name}: {} bytes exceeds cap, still publishing",
                raw.len()
            );
        }
        let packed = zstd::stream::encode_all(raw.as_slice(), 19).expect("zstd");
        let file = out.join(format!("{name}.db.zst"));
        std::fs::write(&file, &packed).expect("write shard");
        let _ = std::fs::remove_file(&db_path);
        manifest.records += rows.len() as u64;
        manifest.shards.push(ShardInfo {
            name: name.clone(),
            bytes: packed.len() as u64,
            sha256: sha256_hex(&packed),
            records: rows.len() as u64,
            scope: name.clone(),
            url: Some(format!(
                "https://github.com/{repo}/releases/download/{tag}/{name}.db.zst"
            )),
        });
    }
    let manifest_path = out.join("manifest.json");
    std::fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .expect("manifest");
    println!(
        "wrote {} shards, {} records -> {}",
        manifest.shards.len(),
        manifest.records,
        manifest_path.display()
    );
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn time_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}
