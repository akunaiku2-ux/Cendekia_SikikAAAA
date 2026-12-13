//! Small helpers shared by provider modules: abstract reconstruction, date parsing,
//! string list coercion from loosely-typed JSON.

use serde_json::Value;

/// Rebuild an abstract from an OpenAlex inverted index (`{word: [positions]}`).
pub fn abstract_from_inverted_index(v: &Value) -> Option<String> {
    let obj = v.as_object()?;
    let mut pairs: Vec<(usize, &str)> = Vec::new();
    for (word, positions) in obj {
        if let Some(arr) = positions.as_array() {
            for p in arr {
                if let Some(i) = p.as_u64() {
                    pairs.push((i as usize, word.as_str()));
                }
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    pairs.sort_by_key(|(i, _)| *i);
    let mut out = String::new();
    let mut last = 0;
    for (i, w) in pairs {
        while last < i {
            out.push(' ');
            last += 1;
        }
        out.push_str(w);
        out.push(' ');
        last = i + 1;
    }
    Some(out.trim().to_string())
}

/// Extract a 4-digit year from an ISO date or plain string.
pub fn safe_year(date: Option<&str>) -> Option<i32> {
    let d = date?;
    for i in 0..d.len().saturating_sub(3) {
        if let Some(y) = d.get(i..i + 4).and_then(|s| s.parse::<i32>().ok()) {
            if (1500..=2100).contains(&y) {
                return Some(y);
            }
        }
    }
    None
}

/// Coerce a JSON value holding a string or a list of strings into Vec<String>.
pub fn string_list(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a
            .iter()
            .flat_map(|x| match x {
                Value::String(s) => vec![s.clone()],
                Value::Object(o) => o
                    .get("display_name")
                    .or_else(|| o.get("name"))
                    .or_else(|| o.get("value"))
                    .and_then(|s| s.as_str())
                    .map(|s| vec![s.to_string()])
                    .unwrap_or_default(),
                _ => vec![],
            })
            .collect(),
        _ => vec![],
    }
}

/// First string found at `path` in `v`.
pub fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut cur = v;
    for p in path {
        cur = cur.get(*p)?;
    }
    cur.as_str()
}

/// Numeric at path, tolerating strings.
pub fn num_at(v: &Value, path: &[&str]) -> Option<f64> {
    let mut cur = v;
    for p in path {
        cur = cur.get(*p)?;
    }
    cur.as_f64()
        .or_else(|| cur.as_str().and_then(|s| s.parse().ok()))
}

/// Truncate a string to `max` bytes on a char boundary.
pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconstructs_abstract() {
        let v: Value = serde_json::from_str(r#"{"a":[0],"quick":[1],"fox":[2]}"#).unwrap();
        assert_eq!(abstract_from_inverted_index(&v).unwrap(), "a quick fox");
    }

    #[test]
    fn parses_year() {
        assert_eq!(safe_year(Some("2021-05-01")), Some(2021));
        assert_eq!(safe_year(Some("tidak ada")), None);
    }
}
