//! F49 choropleth support: compact binary region format (custom), quantile/equal
//! interval colour scales, name normalization for BPS ↔ geoBoundaries matching.

use serde::{Deserialize, Serialize};

/// Binary format: magic "CNDM" + version u8 + counts, then per-region records.
/// Coordinates are stored as f32 lat/lon in a flat ring buffer; rings are closed implicitly.
pub const MAGIC: &[u8; 4] = b"CNDM";
pub const VERSION: u8 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionShape {
    pub code: String,
    pub name: String,
    pub polygon: Vec<(f32, f32)>,
    pub centroid: (f32, f32),
}

pub fn encode(shapes: &[RegionShape]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&(shapes.len() as u32).to_le_bytes());
    for s in shapes {
        let code = s.code.as_bytes();
        out.extend_from_slice(&(code.len() as u8).to_le_bytes());
        out.extend_from_slice(code);
        let name = s.name.as_bytes();
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(&s.centroid.0.to_le_bytes());
        out.extend_from_slice(&s.centroid.1.to_le_bytes());
        out.extend_from_slice(&(s.polygon.len() as u32).to_le_bytes());
        for (x, y) in &s.polygon {
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
        }
    }
    out
}

pub fn decode(bytes: &[u8]) -> Result<Vec<RegionShape>, String> {
    if bytes.len() < 5 || &bytes[..4] != MAGIC {
        return Err("format peta tidak dikenal".into());
    }
    if bytes[4] != VERSION {
        return Err(format!("versi peta {} tidak didukung", bytes[4]));
    }
    let mut pos = 5usize;
    let read_u32 = |p: &mut usize| -> Result<u32, String> {
        if *p + 4 > bytes.len() {
            return Err("peta terpotong".into());
        }
        let v = u32::from_le_bytes(bytes[*p..*p + 4].try_into().unwrap());
        *p += 4;
        Ok(v)
    };
    let count = read_u32(&mut pos)?;
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        if pos >= bytes.len() {
            return Err("peta terpotong".into());
        }
        let cl = bytes[pos] as usize;
        pos += 1;
        if pos + cl > bytes.len() {
            return Err("peta terpotong".into());
        }
        let code = String::from_utf8_lossy(&bytes[pos..pos + cl]).to_string();
        pos += cl;
        if pos + 2 > bytes.len() {
            return Err("peta terpotong".into());
        }
        let nl = u16::from_le_bytes(bytes[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2;
        let name = String::from_utf8_lossy(&bytes[pos..pos + nl]).to_string();
        pos += nl;
        if pos + 8 > bytes.len() {
            return Err("peta terpotong".into());
        }
        let cx = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
        let cy = f32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap());
        pos += 8;
        let plen = read_u32(&mut pos)? as usize;
        if pos + plen * 8 > bytes.len() {
            return Err("peta terpotong".into());
        }
        let mut polygon = Vec::with_capacity(plen);
        for _ in 0..plen {
            let x = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
            let y = f32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap());
            pos += 8;
            polygon.push((x, y));
        }
        out.push(RegionShape {
            code,
            name,
            polygon,
            centroid: (cx, cy),
        });
    }
    Ok(out)
}

/// Normalized name matching between BPS region names and geoBoundaries names.
pub fn norm_region_name(s: &str) -> String {
    let lower = s.to_lowercase();
    let cleaned: String = lower
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let tokens: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|t| {
            !matches!(
                *t,
                "kabupaten"
                    | "kab"
                    | "kota"
                    | "kabupatenkota"
                    | "provinsi"
                    | "prov"
                    | "reg"
                    | "regency"
                    | "city"
                    | "district"
            )
        })
        .collect();
    tokens.join(" ")
}

/// Point-in-polygon (ray casting) to support tap-to-region.
pub fn contains_point(polygon: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let n = polygon.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = polygon[i];
        let (xj, yj) = polygon[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi + f32::EPSILON) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleKind {
    Quantile,
    EqualInterval,
}

/// Map values to class indices (0..classes-1); None when the value is missing.
pub fn classify(values: &[Option<f64>], classes: usize, kind: ScaleKind) -> Vec<Option<usize>> {
    let present: Vec<f64> = values.iter().flatten().copied().collect();
    if present.is_empty() || classes == 0 {
        return vec![None; values.len()];
    }
    let mut sorted = present.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    match kind {
        ScaleKind::EqualInterval => {
            let min = sorted.first().copied().unwrap_or(0.0);
            let max = sorted.last().copied().unwrap_or(1.0);
            let width = ((max - min) / classes as f64).max(f64::EPSILON);
            values
                .iter()
                .map(|v| v.map(|x| (((x - min) / width).floor() as usize).min(classes - 1)))
                .collect()
        }
        ScaleKind::Quantile => {
            let mut breaks = Vec::with_capacity(classes + 1);
            for i in 0..=classes {
                let idx =
                    ((i as f64 / classes as f64) * (sorted.len() as f64 - 1.0)).round() as usize;
                breaks.push(sorted[idx.min(sorted.len() - 1)]);
            }
            values
                .iter()
                .map(|v| {
                    v.map(|x| {
                        let mut cls = 0;
                        for (i, b) in breaks.iter().enumerate().skip(1) {
                            if x > *b {
                                cls = i;
                            }
                        }
                        cls.min(classes - 1)
                    })
                })
                .collect()
        }
    }
}

/// GeoJSON → RegionShape conversion used by tools/geo (kept here so app and tool agree).
pub fn from_geojson(json: &serde_json::Value) -> Vec<RegionShape> {
    let mut out = Vec::new();
    let Some(features) = json.get("features").and_then(|f| f.as_array()) else {
        return out;
    };
    for f in features {
        let props = f.get("properties").cloned().unwrap_or_default();
        let name = props
            .get("shapeName")
            .or_else(|| props.get("name"))
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let mut code = props
            .get("shapeISO")
            .or_else(|| props.get("ADM2_PCODE"))
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        if code.is_empty() {
            code = format!("GB{}", out.len());
        }
        let geom = f.get("geometry").cloned().unwrap_or_default();
        let coords = geom.get("coordinates").cloned().unwrap_or_default();
        // Take the largest ring (outer) of the first polygon to keep size small.
        let mut best: Vec<(f32, f32)> = Vec::new();
        let candidates: Vec<&serde_json::Value> = match geom.get("type").and_then(|t| t.as_str()) {
            Some("Polygon") => coords
                .as_array()
                .map(|rings| rings.iter().collect())
                .unwrap_or_default(),
            Some("MultiPolygon") => coords
                .as_array()
                .map(|polys| {
                    polys
                        .iter()
                        .filter_map(|p| p.as_array().and_then(|r| r.first()))
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        for ring in candidates {
            let mut points = Vec::new();
            if let Some(arr) = ring.as_array() {
                for pt in arr {
                    if let Some(pair) = pt.as_array() {
                        if pair.len() >= 2 {
                            if let (Some(x), Some(y)) = (pair[0].as_f64(), pair[1].as_f64()) {
                                points.push((x as f32, y as f32));
                            }
                        }
                    }
                }
            }
            if points.len() > best.len() {
                best = points;
            }
        }
        let centroid = if best.is_empty() {
            (0.0, 0.0)
        } else {
            let sx: f32 = best.iter().map(|p| p.0).sum::<f32>() / best.len() as f32;
            let sy: f32 = best.iter().map(|p| p.1).sum::<f32>() / best.len() as f32;
            (sx, sy)
        };
        if !best.is_empty() {
            out.push(RegionShape {
                code,
                name,
                polygon: best,
                centroid,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_roundtrip() {
        let shapes = vec![RegionShape {
            code: "11".into(),
            name: "Aceh".into(),
            polygon: vec![(95.0, 5.0), (96.0, 5.0), (96.0, 4.0)],
            centroid: (95.5, 4.66),
        }];
        let bytes = encode(&shapes);
        let back = decode(&bytes).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].name, "Aceh");
        assert_eq!(back[0].polygon.len(), 3);
    }

    #[test]
    fn point_in_polygon_works() {
        let poly = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert!(contains_point(&poly, 5.0, 5.0));
        assert!(!contains_point(&poly, 15.0, 5.0));
    }

    #[test]
    fn quantile_classes_spread_evenly() {
        let values: Vec<Option<f64>> = (0..100).map(|i| Some(i as f64)).collect();
        let classes = classify(&values, 4, ScaleKind::Quantile);
        let mut counts = [0usize; 4];
        for c in classes.iter().flatten() {
            counts[*c] += 1;
        }
        assert!(counts.iter().all(|c| *c >= 20));
    }

    #[test]
    fn name_normalization_matches_bps_and_geoboundaries() {
        assert_eq!(
            norm_region_name("KABUPATEN ACEH BESAR"),
            norm_region_name("Aceh Besar")
        );
        assert_eq!(
            norm_region_name("Kota Banda Aceh"),
            norm_region_name("Banda Aceh")
        );
    }

    #[test]
    fn decode_rejects_truncated_code() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.push(VERSION);
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.push(10);
        bytes.extend_from_slice(b"abc");
        assert!(decode(&bytes).is_err());
    }
}
