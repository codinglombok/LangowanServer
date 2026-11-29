//! Identifier validation shared by services, stacks and artifacts.
//!
//! Identifiers are the machine-facing names used in `langowanserver.toml`
//! (`[service.apache]`), manifest ids (`id = "mysql"`) and CLI arguments.
//! They are deliberately conservative: lowercase ASCII, digits, `-` and `_`,
//! no shell metacharacters, so they are safe to embed in file names and
//! log lines without escaping.

/// Pattern documented for error messages (enforced by hand, no regex dep).
pub const ID_PATTERN: &str = "^[a-z][a-z0-9_-]{0,63}$";

/// Returns `true` when `id` is a valid identifier.
pub fn is_valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_typical_ids() {
        for id in ["a", "apache", "php-fpm", "mysql_8", "demo-web-1"] {
            assert!(is_valid_id(id), "{id} should be valid");
        }
    }

    #[test]
    fn rejects_bad_ids() {
        for id in [
            "", "9lives", "Apache", "UPPER", "php 8", "php;rm", "dot.name", "ünicode", "-leading",
            "_leading",
        ] {
            assert!(!is_valid_id(id), "{id} should be invalid");
        }
        let too_long = "a".repeat(65);
        assert!(!is_valid_id(&too_long));
    }

    #[test]
    fn accepts_max_length_id() {
        assert!(is_valid_id(&"a".repeat(64)));
    }
}
