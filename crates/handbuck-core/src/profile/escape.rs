//! Writing text into HTML so that none of it is read as HTML.

/// Writes text with `<`, `>`, `&` and `"` escaped. It is safe between two tags and inside an
/// attribute's value in double quotes.
pub(crate) fn text(out: &mut String, words: &str) {
    for character in words.chars() {
        match character {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

/// How many bytes at the start of `words`, which starts with `&`, are a character written by
/// name or by number: `&copy;`, `&#169;`, `&#xA9;`.
fn reference(words: &str) -> Option<usize> {
    let rest = &words[1..];
    let (digits, is_digit): (&str, fn(char) -> bool) =
        if let Some(hex) = rest.strip_prefix("#x").or(rest.strip_prefix("#X")) {
            (hex, |character| character.is_ascii_hexdigit())
        } else if let Some(decimal) = rest.strip_prefix('#') {
            (decimal, |character| character.is_ascii_digit())
        } else {
            (rest, |character| character.is_ascii_alphanumeric())
        };
    let length = digits.find(|character| !is_digit(character))?;
    if length == 0 || length > 32 || !digits[length..].starts_with(';') {
        return None;
    }
    // A number must be the number of a character that can be shown: no control character, no
    // half of a pair, nothing past the last character, and none of the numbers Unicode keeps
    // free. HTML reads every other number as a mistake.
    if rest.starts_with('#') {
        let radix = if rest.len() - digits.len() == 2 {
            16
        } else {
            10
        };
        let number = u32::from_str_radix(&digits[..length], radix).ok()?;
        let character = char::from_u32(number)?;
        let kept_free = (0xfdd0..=0xfdef).contains(&number) || number & 0xfffe == 0xfffe;
        if character.is_control() || kept_free {
            return None;
        }
    }
    Some(words.len() - digits.len() + length + 1)
}

/// Writes text from raw HTML: as [`text`], but a character written by name or by number stays
/// as it is written, so that `&copy;` is shown as the character it names.
pub(crate) fn text_of_html(out: &mut String, words: &str) {
    let mut rest = words;
    while let Some(at) = rest.find('&') {
        text(out, &rest[..at]);
        rest = &rest[at..];
        let kept = reference(rest).unwrap_or(0);
        if kept == 0 {
            out.push_str("&amp;");
            rest = &rest[1..];
        } else {
            out.push_str(&rest[..kept]);
            rest = &rest[kept..];
        }
    }
    text(out, rest);
}

/// An address as a browser would read it from an attribute: characters written by number, and
/// the few written by name that could hide what kind of address it is, turned into
/// themselves. What is not turned stays as its characters, and is later written with its `&`
/// escaped: what is checked is what the page gets.
pub(crate) fn address_of_html(value: &str) -> String {
    const NAMED: [(&str, char); 10] = [
        ("amp;", '&'),
        ("lt;", '<'),
        ("gt;", '>'),
        ("quot;", '"'),
        ("apos;", '\''),
        ("colon;", ':'),
        ("Tab;", '\t'),
        ("NewLine;", '\n'),
        ("sol;", '/'),
        ("bsol;", '\\'),
    ];
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    'text: while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        for (name, character) in NAMED {
            if let Some(after) = rest.strip_prefix(name) {
                out.push(character);
                rest = after;
                continue 'text;
            }
        }
        let (digits, radix) = match rest.strip_prefix("#x").or(rest.strip_prefix("#X")) {
            Some(hex) => (hex, 16),
            None => match rest.strip_prefix('#') {
                Some(decimal) => (decimal, 10),
                None => {
                    out.push('&');
                    continue;
                }
            },
        };
        let length = digits
            .find(|character: char| !character.is_digit(radix))
            .unwrap_or(digits.len());
        if length == 0 {
            out.push('&');
            continue;
        }
        // A number that is no character is the replacement character, as in a browser.
        out.push(
            u32::from_str_radix(&digits[..length], radix)
                .ok()
                .and_then(char::from_u32)
                .filter(|character| *character != '\0')
                .unwrap_or('\u{fffd}'),
        );
        rest = digits[length..]
            .strip_prefix(';')
            .unwrap_or(&digits[length..]);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects T6: the four characters that HTML reads are escaped, between tags and inside an
    /// attribute's value.
    #[test]
    fn the_characters_html_reads_are_escaped() {
        let mut out = String::new();
        text(&mut out, "<script>\"a\" & 'b' &copy;</script>");
        assert_eq!(
            out,
            "&lt;script&gt;&quot;a&quot; &amp; 'b' &amp;copy;&lt;/script&gt;"
        );
    }

    /// Protects the profile's "Characters by name" inside raw HTML: they stay as written, and
    /// an `&` that starts none is escaped.
    #[test]
    fn a_character_written_by_name_in_raw_html_stays() {
        let mut out = String::new();
        text_of_html(
            &mut out,
            "&copy; &#169; &#xA9; &bogus &amp &; &#; &#x; a&b<c> \"q\" &lt;",
        );
        assert_eq!(
            out,
            "&copy; &#169; &#xA9; &amp;bogus &amp;amp &amp;; &amp;#; &amp;#x; a&amp;b&lt;c&gt; &quot;q&quot; &lt;"
        );
    }

    /// Protects the HTML the core writes being well formed: a number that is no character to
    /// show stays the characters it is written with.
    #[test]
    fn a_number_that_is_no_character_is_text() {
        let mut out = String::new();
        text_of_html(
            &mut out,
            "&#0; &#x1; &#xD800; &#x110000; &#xFFFE; &#xFDD0; &#99999999999; &#x1F98C;",
        );
        assert_eq!(
            out,
            "&amp;#0; &amp;#x1; &amp;#xD800; &amp;#x110000; &amp;#xFFFE; &amp;#xFDD0; &amp;#99999999999; &#x1F98C;"
        );
    }

    /// Protects T6, the pitfall of the brief: an address is decoded before it is checked.
    #[test]
    fn an_address_is_decoded_as_a_browser_decodes_it() {
        for (written, read) in [
            ("&#106;avascript:x", "javascript:x"),
            ("&#x6A;avascript&colon;x", "javascript:x"),
            ("&#106avascript:x", "javascript:x"),
            ("&#x6aavascript:x", "\u{6aa}vascript:x"),
            ("java&Tab;script&NewLine;:x", "java\tscript\n:x"),
            ("a?b=1&amp;c=2&d=3", "a?b=1&c=2&d=3"),
            ("&sol;&bsol;example.org", "/\\example.org"),
            (
                "&#0;&#xD800;&#x110000;&#99999999999;",
                "\u{fffd}\u{fffd}\u{fffd}\u{fffd}",
            ),
            ("&unknown;&#;&", "&unknown;&#;&"),
        ] {
            assert_eq!(address_of_html(written), read, "{written}");
        }
    }
}
