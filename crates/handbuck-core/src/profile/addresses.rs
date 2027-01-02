//! The kinds of address a link or an image may have. See "Links and addresses" in
//! `docs/spec/markdown-profile.md`.

/// What an address is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Link,
    Image,
}

/// What an address is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A path, a `#name`, or both: meant from the folder of the document.
    Relative,
    /// An address with one of the allowed kinds before its `:`.
    Absolute,
    /// Anything else. It is shown as text.
    NotAllowed,
}

/// An address without the spaces around it, which are not part of it: a browser drops them
/// too, so what is checked is what is written into the HTML.
pub fn trimmed(address: &str) -> &str {
    address.trim_matches(' ')
}

/// The kind of an address, which is handed over without spaces around it and with the
/// characters written by name or number already turned into themselves.
pub fn kind(address: &str, used_for: Use) -> Kind {
    if address
        .chars()
        .any(|character| character < ' ' || character == '\u{7f}')
    {
        return Kind::NotAllowed;
    }
    let mut first_two = address.chars().take(2);
    let slash = |character: Option<char>| matches!(character, Some('/' | '\\'));
    if slash(first_two.next()) && slash(first_two.next()) {
        return Kind::NotAllowed;
    }
    let before = address
        .find(|character: char| {
            !(character.is_ascii_alphanumeric() || matches!(character, '+' | '.' | '-'))
        })
        .unwrap_or(address.len());
    if before == 0 || !address[before..].starts_with(':') {
        return Kind::Relative;
    }
    let allowed: &[&str] = match used_for {
        Use::Link => &["http", "https", "mailto"],
        Use::Image => &["http", "https"],
    };
    if allowed
        .iter()
        .any(|kind| address[..before].eq_ignore_ascii_case(kind))
    {
        Kind::Absolute
    } else {
        Kind::NotAllowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects T6 and the table of addresses in the profile: what stands before the `:` must
    /// be on the list for its use, in any mix of capitals.
    #[test]
    fn only_the_listed_kinds_are_allowed() {
        for address in [
            "http://example.org",
            "HTTPS://example.org/a?b=c#d",
            "mailto:a@example.org",
            "hTtP:x",
        ] {
            assert_eq!(kind(address, Use::Link), Kind::Absolute, "{address}");
        }
        for address in ["http://example.org/a.png", "https://example.org/a.png"] {
            assert_eq!(kind(address, Use::Image), Kind::Absolute, "{address}");
        }
        assert_eq!(kind("mailto:a@example.org", Use::Image), Kind::NotAllowed);
        for address in [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "vbscript:x",
            "data:text/html,<script>alert(1)</script>",
            "file:///etc/passwd",
            "blob:x",
            "ftp://example.org",
            "tauri://localhost/x",
            "c:\\windows",
            "1:x",
            "a+b.c-d:x",
        ] {
            for used_for in [Use::Link, Use::Image] {
                assert_eq!(kind(address, used_for), Kind::NotAllowed, "{address}");
            }
        }
    }

    /// Protects T6: an address cannot hide its kind behind a control character, which a browser
    /// would drop, or lead to another machine by starting with two slashes of either kind.
    #[test]
    fn control_characters_and_two_slashes_are_not_allowed() {
        for address in [
            "java\tscript:alert(1)",
            "java\nscript:alert(1)",
            "java\rscript:alert(1)",
            "\u{1}javascript:alert(1)",
            "javascript\u{0}:alert(1)",
            "a\u{7f}b",
            "a\tb.md",
            "//example.org/x",
            "\\\\example.org\\x",
            "/\\example.org",
            "\\/example.org",
        ] {
            for used_for in [Use::Link, Use::Image] {
                assert_eq!(kind(address, used_for), Kind::NotAllowed, "{address:?}");
            }
        }
    }

    /// Protects the table of addresses in the profile: everything else is a relative address.
    #[test]
    fn everything_else_is_relative() {
        for address in [
            "",
            "report.md",
            "../report.md#budget",
            "#budget",
            "/docs/report.md",
            "pic one.png",
            "a/b:c",
            "?a=1&b=2",
            ":x",
            "ünïcode/🦌.md",
            "a#b:c",
            "a?b:c",
        ] {
            for used_for in [Use::Link, Use::Image] {
                assert_eq!(kind(address, used_for), Kind::Relative, "{address:?}");
            }
        }
    }

    /// Protects T6: spaces around an address are not part of it, as a browser reads it.
    #[test]
    fn spaces_around_an_address_are_not_part_of_it() {
        assert_eq!(trimmed("  javascript:alert(1) "), "javascript:alert(1)");
        assert_eq!(
            kind(trimmed(" javascript:alert(1)"), Use::Link),
            Kind::NotAllowed
        );
        assert_eq!(trimmed("a b"), "a b");
    }
}
