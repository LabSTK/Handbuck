//! The names of headings, by GitHub's rule. See "The names of headings" in
//! `docs/spec/markdown-profile.md`.

use std::collections::BTreeMap;

/// The names already given in one document, in the order of its headings.
#[derive(Debug, Default)]
pub struct Names {
    given: BTreeMap<String, usize>,
}

impl Names {
    pub fn new() -> Self {
        Self::default()
    }

    /// The name of the next heading of the document, from what the heading reads as.
    pub fn name(&mut self, text: &str) -> String {
        let plain: String = text
            .to_lowercase()
            .chars()
            .filter(|character| character.is_alphanumeric() || matches!(character, '-' | '_' | ' '))
            .map(|character| if character == ' ' { '-' } else { character })
            .collect();
        let mut name = plain.clone();
        while self.given.contains_key(&name) {
            let times = self.given.entry(plain.clone()).or_insert(0);
            *times += 1;
            name = format!("{plain}-{times}");
        }
        self.given.insert(name.clone(), 0);
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(texts: &[&str]) -> Vec<String> {
        let mut names = Names::new();
        texts.iter().map(|text| names.name(text)).collect()
    }

    /// Protects the rule for a heading's name: lower-case, only letters, digits, `-` and `_`,
    /// and a `-` for every space.
    #[test]
    fn a_name_is_made_by_githubs_rule() {
        assert_eq!(
            names(&[
                "Budget",
                "Budget & Plan",
                "Übersicht",
                "a_b-c  d",
                "What's new in 2.0?",
                "🦌",
                "Ünïcode ΣΑΣ 日本語",
                "tab\there",
            ]),
            [
                "budget",
                "budget--plan",
                "übersicht",
                "a_b-c--d",
                "whats-new-in-20",
                "",
                "ünïcode-σας-日本語",
                "tabhere",
            ]
        );
    }

    /// Protects the rule for a name that is taken: `-1`, `-2` and so on, until it is a name no
    /// earlier heading has, also where an earlier heading was written with such an ending.
    #[test]
    fn a_name_that_is_taken_gets_a_number() {
        assert_eq!(
            names(&["Budget", "Budget", "budget", "Budget 1", "Budget"]),
            ["budget", "budget-1", "budget-2", "budget-1-1", "budget-3"]
        );
        assert_eq!(names(&["a-1", "a", "a"]), ["a-1", "a", "a-2"]);
        assert_eq!(names(&["🦌", "🦌"]), ["", "-1"]);
    }
}
