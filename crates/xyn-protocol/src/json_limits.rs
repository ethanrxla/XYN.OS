use std::fmt;

pub const MAX_JSON_DEPTH: usize = 64;
pub const MAX_JSON_ITEMS: usize = 4096;
/// Largest emitted map: 32 inserts on each of 128 tracks and the master.
pub const MAX_RESPONSE_JSON_ITEMS: usize = 129 * 32;
pub const MAX_JSON_STRING_BYTES: usize = 24 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonLimit {
    Depth,
    Items(usize),
    StringBytes,
}

impl fmt::Display for JsonLimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Depth => write!(f, "JSON nesting exceeds {MAX_JSON_DEPTH} containers"),
            Self::Items(maximum) => write!(f, "JSON container exceeds {maximum} items"),
            Self::StringBytes => write!(
                f,
                "encoded JSON string exceeds {MAX_JSON_STRING_BYTES} bytes"
            ),
        }
    }
}

impl std::error::Error for JsonLimit {}

/// O(bytes) preflight with O(MAX_JSON_DEPTH) stack space and no heap allocation.
/// The caller still uses its normal JSON parser for syntax and type validation.
pub fn check_json_limits(bytes: &[u8]) -> Result<(), JsonLimit> {
    check_with_item_limit(bytes, MAX_JSON_ITEMS)
}

/// O(bytes) preflight for native responses, including the full mixer latency map.
pub fn check_response_json_limits(bytes: &[u8]) -> Result<(), JsonLimit> {
    check_with_item_limit(bytes, MAX_RESPONSE_JSON_ITEMS)
}

fn check_with_item_limit(bytes: &[u8], max_items: usize) -> Result<(), JsonLimit> {
    let mut separators = [0; MAX_JSON_DEPTH];
    let mut depth = 0;
    let mut string_start = None;
    let mut escaped = false;
    for (offset, &byte) in bytes.iter().enumerate() {
        if let Some(start) = string_start {
            if !escaped && byte == b'"' {
                string_start = None;
                continue;
            }
            if offset - start >= MAX_JSON_STRING_BYTES {
                return Err(JsonLimit::StringBytes);
            }
            escaped = !escaped && byte == b'\\';
            continue;
        }
        match byte {
            b'"' => string_start = Some(offset + 1),
            b'[' | b'{' => {
                let count = separators.get_mut(depth).ok_or(JsonLimit::Depth)?;
                *count = 0;
                depth += 1;
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth > 0 => {
                let count = &mut separators[depth - 1];
                *count += 1;
                if *count >= max_items {
                    return Err(JsonLimit::Items(max_items));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_limits_accept_the_boundary_and_refuse_the_next_byte_or_item() {
        for (limit, expected, make) in [
            (
                MAX_JSON_DEPTH,
                JsonLimit::Depth,
                nested as fn(usize) -> String,
            ),
            (MAX_JSON_ITEMS, JsonLimit::Items(MAX_JSON_ITEMS), array),
            (MAX_JSON_ITEMS, JsonLimit::Items(MAX_JSON_ITEMS), object),
            (
                MAX_JSON_STRING_BYTES,
                JsonLimit::StringBytes,
                escaped_string,
            ),
        ] {
            assert_eq!(check_json_limits(make(limit).as_bytes()), Ok(()));
            assert_eq!(check_json_limits(make(limit + 1).as_bytes()), Err(expected));
        }
    }

    fn nested(n: usize) -> String {
        format!("{}0{}", "[".repeat(n), "]".repeat(n))
    }
    fn array(n: usize) -> String {
        format!("[{}0]", "0,".repeat(n - 1))
    }
    fn object(n: usize) -> String {
        format!(r#"{{{}"last":0}}"#, r#""key":0,"#.repeat(n - 1))
    }
    fn escaped_string(n: usize) -> String {
        format!("\"{}{}\"", "\\\"".repeat(n / 2), "x".repeat(n % 2))
    }
}
