//! Reading the settings of frontmatter: as much of YAML as the profile says, and no more. See
//! "Frontmatter" in `docs/spec/markdown-profile.md`.

/// The value of a setting: one text, or a list of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    One(String),
    Many(Vec<String>),
}

/// A value without the quotes around all of it. `None` when it is more than a plain text.
fn plain(value: &str) -> Option<&str> {
    let Some(first) = value.chars().next() else {
        return Some(value);
    };
    if matches!(first, '"' | '\'') {
        let inner = value[1..].strip_suffix(first)?;
        return (!inner.contains(first) && !inner.contains('\\')).then_some(inner);
    }
    (!"[]{}|>&*!%@`".contains(first)).then_some(value)
}

/// The settings of a frontmatter block, which is handed over with its two lines of dashes.
/// `None` when a line of it is not one the profile reads: it is then shown as its source.
pub(crate) fn read(block: &str) -> Option<Vec<(String, Value)>> {
    // A `\r\n` gives an empty piece between its two characters, which is a blank line here.
    let mut lines: Vec<&str> = block.split(['\n', '\r']).collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let inside = lines.get(1..lines.len().checked_sub(1)?)?;
    let mut settings: Vec<(String, Value)> = Vec::new();
    // Whether the last setting had nothing after its colon, so that `- value` lines may follow.
    let mut takes_items = false;
    for line in inside {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let indented = line.trim_start();
        if indented == "-" || indented.starts_with("- ") {
            let (Some((_, Value::Many(items))), true) = (settings.last_mut(), takes_items) else {
                return None;
            };
            items.push(plain(indented[1..].trim())?.to_string());
            continue;
        }
        if indented.len() != line.len() {
            return None;
        }
        let colon = line
            .match_indices(':')
            .map(|(at, _)| at)
            .find(|at| matches!(line.as_bytes().get(at + 1), None | Some(b' ' | b'\t')))?;
        let name = &line[..colon];
        let starts_plainly = name
            .chars()
            .next()
            .is_some_and(|first| !"-?:,[]{}#&*!|>'\"%@` \t".contains(first));
        if !starts_plainly
            || name.ends_with([' ', '\t'])
            || settings.iter().any(|(given, _)| given == name)
        {
            return None;
        }
        let value = line[colon + 1..].trim();
        takes_items = value.is_empty();
        let value = if value.is_empty() {
            Value::Many(Vec::new())
        } else if let Some(list) = value.strip_prefix('[') {
            let list = list.strip_suffix(']')?.trim();
            let mut items = Vec::new();
            for item in list.split(',').filter(|_| !list.is_empty()) {
                let item = plain(item.trim())?;
                if item.contains(['[', ']', '{', '}']) {
                    return None;
                }
                items.push(item.to_string());
            }
            Value::Many(items)
        } else {
            Value::One(plain(value)?.to_string())
        };
        settings.push((name.to_string(), value));
    }
    Some(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, value: &str) -> (String, Value) {
        (name.to_string(), Value::One(value.to_string()))
    }

    fn many(name: &str, values: &[&str]) -> (String, Value) {
        (
            name.to_string(),
            Value::Many(values.iter().map(|value| value.to_string()).collect()),
        )
    }

    /// Protects "Frontmatter" in the profile: the lines it reads, with every value as the text
    /// it is written as.
    #[test]
    fn the_lines_of_the_profile_are_read() {
        assert_eq!(
            read(
                "---\r\ntitle: \"The: report\"\r\ndate: 2026-12-31\r\nurl: https://example.org/a\r\ntags: [ one , 'two' ]\r\nnone: []\r\nauthors:\r\n- Ada\r\n  - Grace\r\n# comment\r\n\r\nempty:\r\n...  \r\n"
            ),
            Some(vec![
                one("title", "The: report"),
                one("date", "2026-12-31"),
                one("url", "https://example.org/a"),
                many("tags", &["one", "two"]),
                many("none", &[]),
                many("authors", &["Ada", "Grace"]),
                many("empty", &[]),
            ])
        );
    }

    /// Protects T3 and the brief: frontmatter with any other line is not read, so that it is
    /// shown as its source and nothing of it is guessed.
    #[test]
    fn any_other_line_is_not_read() {
        for inside in [
            "a:\n  b: c",
            "a: |\n  text",
            "a: >\n  text",
            "a: {b: c}",
            "a: [b, [c]]",
            "a: [b",
            "a: \"open",
            "a: 'it''s'",
            "a: \"a \\\" b\"",
            "a: &anchor b",
            "a: *alias",
            "a: !tag b",
            "just text",
            ": : [",
            "- item",
            "a: b\n- item",
            "a: b\na: c",
            "? a\n: b",
            "a : b",
            "\"a\": b",
            "a:\n  - [b]",
        ] {
            assert_eq!(read(&format!("---\n{inside}\n---\n")), None, "{inside}");
        }
    }
}
