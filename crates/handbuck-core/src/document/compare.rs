//! Comparing two lists of top-level blocks, with keys the page can hold on to. See "Keys" in
//! `docs/spec/document-model.md`.

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;

use super::blocks::{Fingerprint, Parsed};
use super::order::longest_rising;

/// The key of a top-level block. It is never written into a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockKey(pub u64);

/// Where new keys come from. They are handed in, so that a test decides them.
pub trait NewKeys {
    fn new_key(&mut self) -> BlockKey;
}

/// A top-level block as it is held between two comparisons: its key and its fingerprint. The
/// text is not held a second time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub key: BlockKey,
    pub fingerprint: Fingerprint,
}

/// What became of a block of the new list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Kept,
    Moved,
    Changed,
    Added,
}

/// One block of the new list: its key, its answer and where it sits in the new text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub key: BlockKey,
    pub answer: Answer,
    pub range: Range<usize>,
}

/// The result of comparing: every block of the new list in order, and the keys that are gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub blocks: Vec<Compared>,
    pub removed: Vec<BlockKey>,
}

/// Gives every top-level block of a text that was parsed for the first time a new key.
pub fn hold(parsed: &Parsed, keys: &mut dyn NewKeys) -> Vec<Held> {
    parsed
        .fingerprints
        .iter()
        .map(|fingerprint| Held {
            key: keys.new_key(),
            fingerprint: *fingerprint,
        })
        .collect()
}

/// Compares the list held from the last parse with a new parse. Gives the comparison and the
/// list to hold from now on. The three steps are those of the specification.
pub fn compare(old: &[Held], new: &Parsed, keys: &mut dyn NewKeys) -> (Comparison, Vec<Held>) {
    let new_prints = &new.fingerprints;
    // For each new block: the old block it is paired with, and whether the pair is kept.
    let mut pair: Vec<Option<usize>> = vec![None; new_prints.len()];
    let mut kept = vec![false; new_prints.len()];
    let mut old_paired = vec![false; old.len()];

    // 1. The same at the start, then the same at the end of what is left.
    let shorter = old.len().min(new_prints.len());
    let start = (0..shorter)
        .take_while(|at| old[*at].fingerprint == new_prints[*at])
        .count();
    let end = (0..shorter - start)
        .take_while(|at| {
            old[old.len() - 1 - at].fingerprint == new_prints[new_prints.len() - 1 - at]
        })
        .count();
    let (old_middle, new_middle) = (start..old.len() - end, start..new_prints.len() - end);
    for at in 0..start {
        (pair[at], kept[at], old_paired[at]) = (Some(at), true, true);
    }
    for at in 0..end {
        let (old_at, new_at) = (old.len() - 1 - at, new_prints.len() - 1 - at);
        (pair[new_at], kept[new_at], old_paired[old_at]) = (Some(old_at), true, true);
    }

    // 2. Each new block with the first old block not yet paired that is the same. The longest
    //    set of pairs in the same order is kept; the others are moved.
    let mut same: BTreeMap<Fingerprint, VecDeque<usize>> = BTreeMap::new();
    for old_at in old_middle {
        same.entry(old[old_at].fingerprint)
            .or_default()
            .push_back(old_at);
    }
    let mut paired_new: Vec<usize> = Vec::new();
    let mut paired_old: Vec<usize> = Vec::new();
    for new_at in new_middle {
        if let Some(old_at) = same
            .get_mut(&new_prints[new_at])
            .and_then(VecDeque::pop_front)
        {
            (pair[new_at], old_paired[old_at]) = (Some(old_at), true);
            paired_new.push(new_at);
            paired_old.push(old_at);
        }
    }
    for place in longest_rising(&paired_old) {
        kept[paired_new[place]] = true;
    }

    // 3. Between two fences, blocks without a pair are paired in order and are changed. New
    //    ones left over are added, old ones left over are removed. For each new block, `fence`
    //    is the old block of the next kept pair, or the end of the old list.
    let mut fences = vec![old.len(); new_prints.len()];
    let mut fence = old.len();
    for new_at in (0..new_prints.len()).rev() {
        if let (true, Some(old_at)) = (kept[new_at], pair[new_at]) {
            fence = old_at;
        }
        fences[new_at] = fence;
    }
    let mut blocks: Vec<Compared> = Vec::with_capacity(new_prints.len());
    let mut removed: Vec<BlockKey> = Vec::new();
    // The old blocks before this one have their answer.
    let mut old_at = 0;
    for (new_at, block) in new.blocks.iter().enumerate() {
        let (key, answer) = match pair[new_at] {
            Some(paired) if kept[new_at] => {
                removed.extend(
                    (old_at..paired)
                        .filter(|at| !old_paired[*at])
                        .map(|at| old[at].key),
                );
                old_at = paired + 1;
                (old[paired].key, Answer::Kept)
            }
            Some(paired) => (old[paired].key, Answer::Moved),
            None => match (old_at..fences[new_at]).find(|at| !old_paired[*at]) {
                Some(place) => {
                    removed.extend(
                        (old_at..place)
                            .filter(|at| !old_paired[*at])
                            .map(|at| old[at].key),
                    );
                    old_at = place + 1;
                    (old[place].key, Answer::Changed)
                }
                None => (keys.new_key(), Answer::Added),
            },
        };
        blocks.push(Compared {
            key,
            answer,
            range: block.range.clone(),
        });
    }
    removed.extend(
        (old_at..old.len())
            .filter(|at| !old_paired[*at])
            .map(|at| old[at].key),
    );

    let held = blocks
        .iter()
        .zip(new_prints)
        .map(|(block, fingerprint)| Held {
            key: block.key,
            fingerprint: *fingerprint,
        })
        .collect();
    (Comparison { blocks, removed }, held)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::parse;

    /// Keys counted up from 1.
    struct Counted(u64);

    impl NewKeys for Counted {
        fn new_key(&mut self) -> BlockKey {
            self.0 += 1;
            BlockKey(self.0)
        }
    }

    /// Compares two texts, with the blocks of the first keyed 1, 2, 3 and so on, and writes the
    /// result out: "kept 1, changed 2, added 4; removed 3".
    fn compared(old: &str, new: &str) -> String {
        let mut keys = Counted(0);
        let held = hold(&parse(old), &mut keys);
        let parsed = parse(new);
        let (comparison, now_held) = compare(&held, &parsed, &mut keys);
        // What is held from now on is the new list with the keys of the comparison.
        assert_eq!(
            now_held,
            comparison
                .blocks
                .iter()
                .zip(&parsed.fingerprints)
                .map(|(block, fingerprint)| Held {
                    key: block.key,
                    fingerprint: *fingerprint
                })
                .collect::<Vec<_>>()
        );
        // The ranges are those of the new text.
        assert_eq!(
            comparison
                .blocks
                .iter()
                .map(|block| block.range.clone())
                .collect::<Vec<_>>(),
            parsed
                .blocks
                .iter()
                .map(|block| block.range.clone())
                .collect::<Vec<_>>()
        );
        // No key appears twice.
        let mut all: Vec<BlockKey> = comparison.blocks.iter().map(|block| block.key).collect();
        all.extend(&comparison.removed);
        all.sort();
        let count = all.len();
        all.dedup();
        assert_eq!(all.len(), count, "a key appears twice: {comparison:?}");

        let blocks: Vec<String> = comparison
            .blocks
            .iter()
            .map(|block| {
                let answer = match block.answer {
                    Answer::Kept => "kept",
                    Answer::Moved => "moved",
                    Answer::Changed => "changed",
                    Answer::Added => "added",
                };
                format!("{answer} {}", block.key.0)
            })
            .collect();
        let removed: Vec<String> = comparison
            .removed
            .iter()
            .map(|key| key.0.to_string())
            .collect();
        if removed.is_empty() {
            blocks.join(", ")
        } else {
            format!("{}; removed {}", blocks.join(", "), removed.join(" "))
        }
    }

    /// A text of one short paragraph for each word.
    fn paragraphs(words: &str) -> String {
        words
            .split(' ')
            .filter(|word| !word.is_empty())
            .map(|word| format!("{word}\n\n"))
            .collect()
    }

    fn compared_paragraphs(old: &str, new: &str) -> String {
        compared(&paragraphs(old), &paragraphs(new))
    }

    /// Protects the key of a block while a person types into it: the block at the same place
    /// keeps its key, also when it is the only block, the first or the last.
    #[test]
    fn a_block_that_is_typed_into_keeps_its_key() {
        assert_eq!(compared_paragraphs("a", "a2"), "changed 1");
        assert_eq!(
            compared_paragraphs("a b c", "a2 b c"),
            "changed 1, kept 2, kept 3"
        );
        assert_eq!(
            compared_paragraphs("a b c", "a b2 c"),
            "kept 1, changed 2, kept 3"
        );
        assert_eq!(
            compared_paragraphs("a b c", "a b c2"),
            "kept 1, kept 2, changed 3"
        );
        // A paragraph that becomes a heading is still the block at that place.
        assert_eq!(compared("a\n\nb\n", "a\n\n# b\n"), "kept 1, changed 2");
    }

    /// Protects the answers `added` and `removed`: a new block gets a new key, and the key of a
    /// block that is gone is listed.
    #[test]
    fn a_new_block_gets_a_new_key_and_a_gone_one_is_listed() {
        assert_eq!(
            compared_paragraphs("a c", "a b c"),
            "kept 1, added 3, kept 2"
        );
        assert_eq!(
            compared_paragraphs("a b c", "a c"),
            "kept 1, kept 3; removed 2"
        );
        assert_eq!(compared_paragraphs("", "a b"), "added 1, added 2");
        assert_eq!(compared_paragraphs("a b", ""), "; removed 1 2");
        assert_eq!(compared_paragraphs("a", "a b"), "kept 1, added 2");
        assert_eq!(compared_paragraphs("b", "a b"), "added 2, kept 1");
        // Two changed and one more: paired first with first, the one left over is added.
        assert_eq!(
            compared_paragraphs("a b c d", "a x y z d"),
            "kept 1, changed 2, changed 3, added 5, kept 4"
        );
        assert_eq!(
            compared_paragraphs("a b c d", "a x d"),
            "kept 1, changed 2, kept 4; removed 3"
        );
    }

    /// Protects the answer `moved`: a block with the same content at another place keeps its
    /// key, and the blocks it passed are kept, not changed.
    #[test]
    fn a_block_that_moves_keeps_its_key() {
        assert_eq!(
            compared_paragraphs("a b c d", "d a b c"),
            "moved 4, kept 1, kept 2, kept 3"
        );
        assert_eq!(
            compared_paragraphs("a b c d", "b c d a"),
            "kept 2, kept 3, kept 4, moved 1"
        );
        // The kept blocks need not be neighbours: a, b, c and d are kept, p and q moved.
        assert_eq!(
            compared_paragraphs("p a b c d q", "q a x b y c d p"),
            "moved 6, kept 2, added 7, kept 3, added 8, kept 4, kept 5, moved 1"
        );
        // Two blocks that change places: one is kept and one moved, and both keep their keys.
        let swapped = compared_paragraphs("b c", "c b");
        assert!(
            swapped == "moved 2, kept 1" || swapped == "kept 2, moved 1",
            "{swapped}"
        );
        // A move and an edit in one step.
        assert_eq!(
            compared_paragraphs("a b c d", "d a b2 c"),
            "moved 4, kept 1, changed 2, kept 3"
        );
    }

    /// Protects the rule that no key is used twice: blocks with the same content are paired
    /// one with one, at the start first and then at the end of what is left.
    #[test]
    fn blocks_with_the_same_content_are_paired_one_with_one() {
        assert_eq!(compared_paragraphs("a a", "a"), "kept 1; removed 2");
        assert_eq!(compared_paragraphs("a", "a a"), "kept 1, added 2");
        assert_eq!(
            compared_paragraphs("a a a", "a a"),
            "kept 1, kept 2; removed 3"
        );
        assert_eq!(
            compared_paragraphs("a b a", "a a b a"),
            "kept 1, added 4, kept 2, kept 3"
        );
    }

    /// Protects the pitfall of the brief: a block whose bytes are untouched is `changed` when
    /// the link definition or the footnote it uses changed. A block that uses neither is kept.
    #[test]
    fn a_block_is_changed_when_a_definition_it_uses_changed() {
        assert_eq!(
            compared(
                "plain\n\nsee [a]\n\n[a]: /x\n",
                "plain\n\nsee [a]\n\n[a]: /y\n"
            ),
            "kept 1, changed 2, changed 3"
        );
        // The definition appears: the paragraph that waited for it is changed.
        assert_eq!(
            compared("plain\n\nsee [a]\n", "plain\n\nsee [a]\n\n[a]: /y\n"),
            "kept 1, changed 2, added 3"
        );
        // A footnote used earlier in the text renumbers the ones after it.
        assert_eq!(
            compared(
                "plain\n\np[^a]\n\n[^a]: one\n\n[^b]: two\n",
                "plain[^b]\n\np[^a]\n\n[^a]: one\n\n[^b]: two\n"
            ),
            "changed 1, changed 2, changed 3, changed 4"
        );
    }

    /// Protects the pitfall of the brief (finding 3 of the review of 0.1.2): a name is compared
    /// as the parser compares it. `[ẞ]` is a link to the definition of `SS`, and `[^ẞ]` a
    /// reference to the footnote `SS`, so a block that holds one is `changed` when that
    /// definition changes or goes.
    #[test]
    fn a_block_is_changed_when_a_definition_the_parser_gives_it_changed() {
        assert_eq!(
            compared("see [ẞ]\n\n[SS]: /x\n", "see [ẞ]\n\n[SS]: /y\n"),
            "changed 1, changed 2"
        );
        assert_eq!(
            compared("see [ss]\n\n[SS]: /x\n", "see [ss]\n\n[SS]: /y\n"),
            "changed 1, changed 2"
        );
        assert_eq!(
            compared("x[^ẞ]\n\npara\n\n[^SS]: note\n", "x[^ẞ]\n\npara\n"),
            "changed 1, kept 2; removed 3"
        );
        assert_eq!(
            compared("x[^ss]\n\npara\n\n[^SS]: note\n", "x[^ss]\n\npara\n"),
            "changed 1, kept 2; removed 3"
        );
    }

    /// Protects determinism (finding 3 of the review of 0.1.2): a text compared with itself
    /// keeps every block, two hundred times out of two hundred, also where two definitions
    /// have names that differ only in a no-break space.
    #[test]
    fn a_text_compared_with_itself_keeps_every_block() {
        let text = "see [a b]\n\n[a b]: /x\n\n[a\u{a0}b]: /y\n";
        for _ in 0..200 {
            assert_eq!(compared(text, text), "kept 1, kept 2, kept 3");
        }
    }

    /// Protects the property of the brief on one case: the result, applied to the old list,
    /// gives the new list. Kept and moved blocks are taken from the old list by key.
    #[test]
    fn the_result_applied_to_the_old_list_gives_the_new_list() {
        let old = paragraphs("p a b c d q");
        let new = paragraphs("q a x b y c2 d p");
        let mut keys = Counted(0);
        let old_parsed = parse(&old);
        let held = hold(&old_parsed, &mut keys);
        let old_sources: Vec<(BlockKey, &str)> = held
            .iter()
            .zip(&old_parsed.blocks)
            .map(|(held, block)| (held.key, &old[block.range.clone()]))
            .collect();
        let (comparison, _) = compare(&held, &parse(&new), &mut keys);
        let rebuilt: String = comparison
            .blocks
            .iter()
            .map(|block| match block.answer {
                Answer::Kept | Answer::Moved => {
                    old_sources
                        .iter()
                        .find(|(key, _)| *key == block.key)
                        .expect("a kept block is in the old list")
                        .1
                }
                Answer::Changed | Answer::Added => &new[block.range.clone()],
            })
            .map(|source| format!("{source}\n"))
            .collect();
        assert_eq!(rebuilt, new);
    }
}
