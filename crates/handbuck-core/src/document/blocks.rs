//! Parsing a text into blocks that know where they sit in it. See "Blocks" in
//! `docs/spec/document-model.md`.

use std::collections::BTreeMap;
use std::ops::Range;

use pulldown_cmark::{CowStr, Event, LinkType, Options, Parser, Tag, TagEnd};
use unicase::UniCase;

use super::NESTING_LIMIT;
use super::positions::after_line_ending;
use super::text::BYTE_ORDER_MARK;
use crate::profile::names::Names;

/// What a block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    /// With its level, from 1 to 6.
    Heading(u8),
    Quote,
    Code,
    Html,
    List,
    ListItem,
    Table,
    TableHead,
    TableRow,
    TableCell,
    Rule,
    Frontmatter,
    FootnoteDefinition,
    LinkDefinition,
    /// Text the parser gave no block for. It is shown as its source.
    Source,
    /// What lies deeper than the nesting limit. It is shown as its source.
    TooDeep,
}

impl BlockKind {
    /// The name of the kind, as the specification writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Heading(_) => "heading",
            Self::Quote => "quote",
            Self::Code => "code",
            Self::Html => "html",
            Self::List => "list",
            Self::ListItem => "list_item",
            Self::Table => "table",
            Self::TableHead => "table_head",
            Self::TableRow => "table_row",
            Self::TableCell => "table_cell",
            Self::Rule => "rule",
            Self::Frontmatter => "frontmatter",
            Self::FootnoteDefinition => "footnote_definition",
            Self::LinkDefinition => "link_definition",
            Self::Source => "source",
            Self::TooDeep => "too_deep",
        }
    }
}

/// One block: its kind, where it sits in the text, and the blocks inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub range: Range<usize>,
    pub blocks: Vec<Block>,
}

impl Block {
    /// The code of what is wrong with this block, if anything is.
    pub fn code(&self) -> Option<&'static str> {
        (self.kind == BlockKind::TooDeep).then_some("nesting_too_deep")
    }
}

/// What makes a top-level block the same as another: its kind, its bytes, and what it depends
/// on beyond them. 128 bits, with nothing random in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fingerprint(pub u64, pub u64);

/// A heading of a document, at any depth, with what the whole document gives it: its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// From 1 to 6.
    pub level: u8,
    /// What the heading reads as: its text without its marks and without images.
    pub text: String,
    /// Its name for links, by the profile's rule.
    pub name: String,
    /// Where the heading starts in the text.
    pub at: usize,
}

/// The footnotes of a document that are referred to, each with its place in the order in which
/// they are first referred to. Names are compared as the parser compares them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Footnotes(BTreeMap<UniCase<String>, usize>);

impl Footnotes {
    /// The place of a footnote in the order of first use, counted from 0. `None` when nothing
    /// refers to it.
    pub fn place(&self, name: &str) -> Option<usize> {
        self.0.get(&UniCase::new(name.to_string())).copied()
    }
}

/// What parsing a text gives: its top-level blocks in order, the fingerprint of each, and what
/// belongs to the whole document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub blocks: Vec<Block>,
    pub fingerprints: Vec<Fingerprint>,
    /// Every heading that is not nested too deep, in the order of the text.
    pub headings: Vec<Heading>,
    pub footnotes: Footnotes,
}

impl Parsed {
    /// The gaps of a text of this length: before the first top-level block, between two, and
    /// after the last. Always one more than there are top-level blocks.
    pub fn gaps(&self, length: usize) -> Vec<Range<usize>> {
        let mut gaps = Vec::with_capacity(self.blocks.len() + 1);
        let mut at = 0;
        for block in &self.blocks {
            gaps.push(at..block.range.start);
            at = block.range.end;
        }
        gaps.push(at..length);
        gaps
    }
}

/// How the parser is set. See "How the parser is set" in `docs/spec/markdown-profile.md`.
pub(crate) fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_GFM
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_MATH
}

/// Whether a line is `fence` and then nothing but spaces and tabs.
fn is_fence(line: &[u8], fences: &[&[u8]]) -> bool {
    let line = line.trim_ascii_end();
    fences.contains(&line)
}

/// Where the frontmatter of a text ends, when it has some: the first line, at `start`, is
/// `---`, a later line is `---` or `...`, and at least one line lies between them. The end is
/// that of the last line's three characters, before what follows them on the line. The parser
/// is not asked: it also takes such lines further down a document for frontmatter.
fn frontmatter_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = after_line_ending(bytes, start)?;
    if !is_fence(&bytes[start..at], &[b"---"]) {
        return None;
    }
    let first = at;
    while at < bytes.len() {
        let next = after_line_ending(bytes, at).unwrap_or(bytes.len());
        if is_fence(&bytes[at..next], &[b"---", b"..."]) {
            return (at > first).then_some(at + 3);
        }
        at = next;
    }
    None
}

/// The kind of block a tag of the parser opens. `None` for what is inside a block's text.
pub(crate) fn kind_of(tag: &Tag<'_>) -> Option<BlockKind> {
    Some(match tag {
        Tag::Paragraph => BlockKind::Paragraph,
        Tag::Heading { level, .. } => BlockKind::Heading(*level as u8),
        Tag::BlockQuote(_) => BlockKind::Quote,
        Tag::CodeBlock(_) => BlockKind::Code,
        Tag::HtmlBlock => BlockKind::Html,
        Tag::List(_) => BlockKind::List,
        Tag::Item => BlockKind::ListItem,
        Tag::FootnoteDefinition(_) => BlockKind::FootnoteDefinition,
        Tag::Table(_) => BlockKind::Table,
        Tag::TableHead => BlockKind::TableHead,
        Tag::TableRow => BlockKind::TableRow,
        Tag::TableCell => BlockKind::TableCell,
        _ => return None,
    })
}

/// Whether the end of a tag closes a block.
pub(crate) fn closes_a_block(end: &TagEnd) -> bool {
    matches!(
        end,
        TagEnd::Paragraph
            | TagEnd::Heading(_)
            | TagEnd::BlockQuote(_)
            | TagEnd::CodeBlock
            | TagEnd::HtmlBlock
            | TagEnd::List(_)
            | TagEnd::Item
            | TagEnd::FootnoteDefinition
            | TagEnd::Table
            | TagEnd::TableHead
            | TagEnd::TableRow
            | TagEnd::TableCell
    )
}

/// Makes fingerprints: two hashes at once, eight bytes at a time, each a multiply and a mix
/// with its own constants. Nothing in it is random or depends on the machine, so both builds
/// of the core and every run agree.
struct Hasher(u64, u64);

impl Hasher {
    const FIRST: u64 = 0x9e37_79b9_7f4a_7c15;
    const SECOND: u64 = 0xc2b2_ae3d_27d4_eb4f;

    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325, 0x6c62_272e_07bb_0142)
    }

    fn word(&mut self, word: u64) {
        self.0 = (self.0 ^ word).wrapping_mul(Self::FIRST);
        self.0 ^= self.0 >> 29;
        self.1 = (self.1.rotate_left(23) ^ word).wrapping_mul(Self::SECOND);
        self.1 ^= self.1 >> 31;
    }

    /// One part of what is hashed, with its length, so that two parts cannot run into each other.
    fn part(&mut self, bytes: &[u8]) {
        self.word(bytes.len() as u64);
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.word(u64::from_le_bytes(*word));
        }
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.word(u64::from_le_bytes(last));
    }

    fn finish(mut self) -> Fingerprint {
        self.word(0x1234_5678_9abc_def1);
        self.word(0);
        Fingerprint(self.0, self.1)
    }
}

/// Where the line that holds `at` starts.
fn line_start(bytes: &[u8], at: usize) -> usize {
    bytes[..at]
        .iter()
        .rposition(|byte| matches!(byte, b'\n' | b'\r'))
        .map_or(0, |ending| ending + 1)
}

/// The end of the last line of `start..end` that is not blank, with its line ending.
fn end_of_last_line(bytes: &[u8], start: usize, end: usize) -> usize {
    let blank = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\n' | b'\r');
    let mut at = bytes[start..end]
        .iter()
        .rposition(|byte| !blank(byte))
        .map_or(start, |last| start + last + 1);
    while matches!(bytes.get(at), Some(b' ' | b'\t')) {
        at += 1;
    }
    match (bytes.get(at), bytes.get(at + 1)) {
        (Some(b'\r'), Some(b'\n')) => at + 2,
        (Some(b'\n' | b'\r'), _) => at + 1,
        _ => at,
    }
}

/// Cuts the blocks inside a block at its edges and at the end of the block before each.
fn cut_inside(blocks: &mut [Block], within: &Range<usize>) {
    let mut after = within.start;
    for block in blocks {
        let start = block.range.start.clamp(after, within.end);
        let end = block.range.end.clamp(start, within.end);
        block.range = start..end;
        after = end;
        cut_inside(&mut block.blocks, &(start..end));
    }
}

/// The runs of lines in `gap` that are not blank, each as one range of whole lines.
fn runs_of_lines(bytes: &[u8], gap: Range<usize>) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    let mut open: Option<usize> = None;
    let mut at = gap.start;
    while at < gap.end {
        let next = after_line_ending(bytes, at).map_or(gap.end, |next| next.min(gap.end));
        let blank = bytes[at..next]
            .iter()
            .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
        match (blank, open) {
            (false, None) => open = Some(at),
            (true, Some(start)) => {
                runs.push(start..at);
                open = None;
            }
            _ => {}
        }
        at = next;
    }
    if let Some(start) = open {
        runs.push(start..gap.end);
    }
    runs
}

/// The name of a footnote as the parser compares names: by Unicode case folding, with the
/// crate the parser folds them with. The core compares no other name by itself.
type FootnoteName<'a> = UniCase<CowStr<'a>>;

/// What a block depends on beyond its own bytes. All of it is what the parser reports: no name
/// is looked up a second time here.
enum DependsOn<'a> {
    /// A link or an image written as a reference, which the parser resolved: the address and
    /// the title it resolved to, hashed.
    Resolved(Fingerprint),
    /// A reference to a footnote, or the definition of one.
    Footnote(FootnoteName<'a>),
    /// A heading, by its place among the headings of the document: its name.
    Name(usize),
}

/// Something in the text that a block depends on, with where it stands.
struct Use<'a> {
    at: usize,
    on: DependsOn<'a>,
}

/// Where the part of a text starts that the parser is given: after a byte-order mark and
/// after frontmatter.
pub(crate) fn parsed_from(text: &str) -> usize {
    let skipped = if text.starts_with(BYTE_ORDER_MARK) {
        BYTE_ORDER_MARK.len_utf8()
    } else {
        0
    };
    frontmatter_end(text.as_bytes(), skipped).unwrap_or(skipped)
}

/// Parses a text into blocks.
pub fn parse(text: &str) -> Parsed {
    let bytes = text.as_bytes();
    // The parser reads a byte-order mark as text, so it is not given to it.
    let skipped = if text.starts_with(BYTE_ORDER_MARK) {
        BYTE_ORDER_MARK.len_utf8()
    } else {
        0
    };
    // Frontmatter is not given to it either.
    let frontmatter = frontmatter_end(bytes, skipped).map(|end| skipped..end);
    let skipped_bytes = skipped;
    let skipped = frontmatter.as_ref().map_or(skipped, |range| range.end);
    let body = &text[skipped..];

    let mut uses: Vec<Use<'_>> = Vec::new();
    let parser = Parser::new_ext(body, options());
    // Where each link definition is written. The parser hands them over in an order that
    // differs from one parse to the next, so nothing but their places is taken from here, and
    // the blocks made of them are sorted below.
    let definition_ranges: Vec<Range<usize>> = parser
        .reference_definitions()
        .iter()
        .map(|(_, definition)| definition.span.start + skipped..definition.span.end + skipped)
        .collect();

    // The tree as the parser reports it.
    let mut top: Vec<Block> = Vec::new();
    if let Some(range) = frontmatter {
        top.push(Block {
            kind: BlockKind::Frontmatter,
            range,
            blocks: Vec::new(),
        });
    }
    let mut open: Vec<Block> = Vec::new();
    // While a block that is too deep is open: how many tags are open inside it, itself counted.
    let mut too_deep = 0usize;
    // Each footnote that is referred to, with its place in the order of first use.
    let mut footnotes_in_order: BTreeMap<FootnoteName<'_>, usize> = BTreeMap::new();
    // The headings, and the one that is open: what it reads as is gathered until it ends.
    let mut headings: Vec<Heading> = Vec::new();
    let mut names = Names::new();
    let mut heading: Option<Heading> = None;
    let mut images_open = 0usize;
    let close = |block: Block, open: &mut Vec<Block>, top: &mut Vec<Block>| match open.last_mut() {
        Some(parent) => parent.blocks.push(block),
        None => top.push(block),
    };
    for (event, range) in parser.into_offset_iter() {
        let range = range.start + skipped..range.end + skipped;
        if too_deep > 0 {
            match event {
                Event::Start(_) => too_deep += 1,
                Event::End(_) => too_deep -= 1,
                _ => {}
            }
            continue;
        }
        match event {
            Event::Text(words) | Event::Code(words) => {
                if let Some(heading) = heading.as_mut().filter(|_| images_open == 0) {
                    heading.text.push_str(&words);
                }
            }
            // Math is shown as it is written, dollar signs included.
            Event::InlineMath(_) | Event::DisplayMath(_) => {
                if let Some(heading) = heading.as_mut().filter(|_| images_open == 0) {
                    heading.text.push_str(&text[range]);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(heading) = heading.as_mut().filter(|_| images_open == 0) {
                    heading.text.push(' ');
                }
            }
            Event::End(TagEnd::Image) => images_open = images_open.saturating_sub(1),
            Event::Start(tag) => {
                match &tag {
                    Tag::Image { .. } => images_open += 1,
                    Tag::Heading { level, .. } if open.len() < NESTING_LIMIT => {
                        heading = Some(Heading {
                            level: *level as u8,
                            text: String::new(),
                            name: String::new(),
                            at: range.start,
                        });
                    }
                    _ => {}
                }
                if let Tag::FootnoteDefinition(label) = &tag {
                    uses.push(Use {
                        at: range.start,
                        on: DependsOn::Footnote(UniCase::new(label.clone())),
                    });
                }
                // A link or an image that the parser resolved through a definition carries
                // the address and the title of that definition.
                if let Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    ..
                }
                | Tag::Image {
                    link_type,
                    dest_url,
                    title,
                    ..
                } = &tag
                    && !matches!(
                        link_type,
                        LinkType::Inline
                            | LinkType::Autolink
                            | LinkType::Email
                            | LinkType::WikiLink { .. }
                    )
                {
                    let mut hasher = Hasher::new();
                    hasher.part(dest_url.as_bytes());
                    hasher.part(title.as_bytes());
                    uses.push(Use {
                        at: range.start,
                        on: DependsOn::Resolved(hasher.finish()),
                    });
                }
                let Some(kind) = kind_of(&tag) else { continue };
                if open.len() >= NESTING_LIMIT {
                    let block = Block {
                        kind: BlockKind::TooDeep,
                        range,
                        blocks: Vec::new(),
                    };
                    close(block, &mut open, &mut top);
                    too_deep = 1;
                } else {
                    open.push(Block {
                        kind,
                        range,
                        blocks: Vec::new(),
                    });
                }
            }
            Event::End(end) if closes_a_block(&end) => {
                if let Some(mut ended) = heading.take() {
                    ended.name = names.name(&ended.text);
                    uses.push(Use {
                        at: ended.at,
                        on: DependsOn::Name(headings.len()),
                    });
                    headings.push(ended);
                }
                if let Some(block) = open.pop() {
                    close(block, &mut open, &mut top);
                }
            }
            // A rule is the one block that no tag opens. It is held to the limit all the same.
            Event::Rule => {
                let kind = if open.len() >= NESTING_LIMIT {
                    BlockKind::TooDeep
                } else {
                    BlockKind::Rule
                };
                let block = Block {
                    kind,
                    range,
                    blocks: Vec::new(),
                };
                close(block, &mut open, &mut top);
            }
            // The parser reports a reference only where the footnote has a definition.
            Event::FootnoteReference(label) => {
                let number = footnotes_in_order.len();
                footnotes_in_order
                    .entry(UniCase::new(label.clone()))
                    .or_insert(number);
                uses.push(Use {
                    at: range.start,
                    on: DependsOn::Footnote(UniCase::new(label)),
                });
            }
            _ => {}
        }
    }

    // Link definitions at the top level are blocks. The parser reports them apart.
    let reported = top.len();
    for range in definition_ranges {
        // The blocks of the parser are in the order of the text.
        let before = top[..reported].partition_point(|block| block.range.start <= range.start);
        let inside_a_block = before > 0 && range.start < top[before - 1].range.end;
        if !inside_a_block {
            top.push(Block {
                kind: BlockKind::LinkDefinition,
                range,
                blocks: Vec::new(),
            });
        }
    }
    top.sort_by_key(|block| block.range.start);

    // A top-level block covers whole lines.
    let skipped = skipped_bytes;
    let mut after = skipped;
    for block in &mut top {
        let start = line_start(bytes, block.range.start).max(after);
        let end = end_of_last_line(bytes, start, block.range.end.max(start));
        block.range = start..end;
        after = end;
    }
    top.retain(|block| !block.range.is_empty());

    // Lines that are not blank and that no block covers are `source` blocks.
    let mut blocks: Vec<Block> = Vec::with_capacity(top.len());
    let mut at = skipped;
    let source = |gap: Range<usize>, blocks: &mut Vec<Block>| {
        for range in runs_of_lines(bytes, gap) {
            blocks.push(Block {
                kind: BlockKind::Source,
                range,
                blocks: Vec::new(),
            });
        }
    };
    for mut block in top {
        source(at..block.range.start, &mut blocks);
        at = block.range.end;
        let range = block.range.clone();
        cut_inside(&mut block.blocks, &range);
        blocks.push(block);
    }
    source(at..bytes.len(), &mut blocks);

    // What each top-level block depends on, in the order of the text, and with that its
    // fingerprint. The parser reports in that order; the sort holds it whatever it does.
    uses.sort_by_key(|used| used.at);
    let fingerprints = blocks
        .iter()
        .map(|block| {
            let mut hasher = Hasher::new();
            hasher.part(block.kind.name().as_bytes());
            if let BlockKind::Heading(level) = block.kind {
                hasher.part(&[level]);
            }
            hasher.part(&bytes[block.range.clone()]);
            let first = uses.partition_point(|used| used.at < block.range.start);
            for used in uses[first..]
                .iter()
                .take_while(|used| used.at < block.range.end)
            {
                match &used.on {
                    DependsOn::Resolved(to) => {
                        hasher.part(b"resolved");
                        hasher.part(&to.0.to_le_bytes());
                        hasher.part(&to.1.to_le_bytes());
                    }
                    DependsOn::Footnote(name) => match footnotes_in_order.get(name) {
                        Some(number) => {
                            hasher.part(b"footnote");
                            hasher.part(&(*number as u64).to_le_bytes());
                        }
                        None => hasher.part(b"a footnote nothing refers to"),
                    },
                    DependsOn::Name(heading) => {
                        hasher.part(b"name");
                        hasher.part(headings[*heading].name.as_bytes());
                    }
                }
            }
            hasher.finish()
        })
        .collect();

    Parsed {
        blocks,
        fingerprints,
        headings,
        footnotes: Footnotes(
            footnotes_in_order
                .into_iter()
                .map(|(name, place)| (UniCase::new(name.into_inner().into_string()), place))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::NESTING_LIMIT;

    /// The tree of a text, one block to a line: its kind, its range, and deeper blocks indented.
    fn shape(text: &str) -> String {
        fn write(blocks: &[Block], depth: usize, out: &mut String) {
            for block in blocks {
                let level = match block.kind {
                    BlockKind::Heading(level) => format!("({level})"),
                    _ => String::new(),
                };
                out.push_str(&format!(
                    "{}{}{level} {}..{}\n",
                    "  ".repeat(depth),
                    block.kind.name(),
                    block.range.start,
                    block.range.end
                ));
                write(&block.blocks, depth + 1, out);
            }
        }
        let mut out = String::new();
        write(&parse(text).blocks, 0, &mut out);
        out
    }

    /// The top-level blocks and the gaps of a text, put together again.
    fn put_together(text: &str) -> String {
        let parsed = parse(text);
        let gaps = parsed.gaps(text.len());
        assert_eq!(gaps.len(), parsed.blocks.len() + 1, "{text:?}");
        let mut out = String::new();
        for (at, gap) in gaps.iter().enumerate() {
            out.push_str(&text[gap.clone()]);
            if let Some(block) = parsed.blocks.get(at) {
                assert_eq!(gap.end, block.range.start, "{text:?}");
                assert_eq!(block.range.end, gaps[at + 1].start, "{text:?}");
                assert!(!block.range.is_empty(), "{text:?}");
                out.push_str(&text[block.range.clone()]);
            }
        }
        out
    }

    const SAMPLES: [&str; 22] = [
        "",
        "\n",
        "  \n\t\n",
        "\u{feff}",
        "\u{feff}  \n# h\n",
        "one\ntwo\n\nthree\n",
        "one\r\ntwo\r\n\r\nthree",
        "one\rtwo\r\rthree",
        "   # head\n  para\n",
        "Title\n===\n\nnext\n",
        "| a | b |\n|---|---|\n| 1 | 2 |\n\nafter",
        "- one\n  - two\n    more\n  - three\n- four\n\n  para in four\n",
        "> quote\nlazy\n\n- item\nlazy item\n",
        "para\n\n    code\n    more\n\nafter\n",
        "```rust\nfn x() {}\n```\nafter\n",
        "```\na\n\n\n",
        "[a]: /x\n[a]: /y\n\ntext [a]\n",
        "text[^1]\n\n[^1]: note\n    continued\n\nafter\n",
        "---\ntitle: x\n---\n\n# h\n",
        "<details>\n<summary>s</summary>\n\ninside\n\n</details>\n",
        "1. a\n2. b\n\n3) c\n\n\n",
        "para  \n   \n\t\nnext",
    ];

    /// Protects T1 at the level of the model: the top-level blocks and the gaps, put together,
    /// are the text's bytes again, and there is one more gap than blocks.
    #[test]
    fn the_blocks_and_the_gaps_are_the_text_again() {
        for text in SAMPLES {
            assert_eq!(put_together(text), text, "{text:?}");
        }
    }

    /// Protects T3 at the level of the model: a gap holds blank lines and nothing else, and the
    /// first gap the byte-order mark. Nothing a person wrote is ever in a gap.
    #[test]
    fn a_gap_holds_only_blank_lines() {
        for text in SAMPLES {
            let parsed = parse(text);
            for (at, gap) in parsed.gaps(text.len()).iter().enumerate() {
                let mut held = &text[gap.clone()];
                if at == 0 {
                    held = held.strip_prefix('\u{feff}').unwrap_or(held);
                }
                assert!(
                    held.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r')),
                    "{text:?}: the gap {gap:?} holds {held:?}"
                );
            }
        }
    }

    /// Protects the rule for a top-level block's range: whole lines, with the indentation
    /// before the block and the ending of its last line, without the blank lines after it.
    #[test]
    fn a_top_level_block_covers_whole_lines() {
        assert_eq!(
            shape("   # head\n  para\n"),
            "heading(1) 0..10\nparagraph 10..17\n"
        );
        assert_eq!(
            shape("one\ntwo\n\nthree\n"),
            "paragraph 0..8\nparagraph 9..15\n"
        );
        // Spaces at the end of the last line are in the block; lines of spaces are not.
        assert_eq!(
            shape("para  \n   \n\t\nnext"),
            "paragraph 0..7\nparagraph 13..17\n"
        );
        // A fence and frontmatter get the ending of their last line, which the parser leaves out.
        assert_eq!(
            shape("```rust\nfn x() {}\n```\nafter\n"),
            "code 0..22\nparagraph 22..28\n"
        );
        assert_eq!(
            shape("---\ntitle: x\n---\n\n# h\n"),
            "frontmatter 0..17\nheading(1) 18..22\n"
        );
        // An indented code block starts at the start of its line, not after the indentation.
        assert_eq!(
            shape("para\n\n    code\n    more\n\nafter\n"),
            "paragraph 0..5\ncode 6..24\nparagraph 25..31\n"
        );
        assert_eq!(
            shape("a\n\n---\n\nb\n"),
            "paragraph 0..2\nrule 3..7\nparagraph 8..10\n"
        );
        // Blank lines at the end of a code block that nothing closes are in the gap.
        assert_eq!(shape("```\na\n\n\n"), "code 0..6\n");
    }

    /// Protects T1: Windows line endings, a `\r` alone and a missing last line ending are
    /// lines like any other.
    /// Protects the profile's rule for frontmatter (`docs/spec/markdown-profile.md`): only the
    /// very top of a document holds it, and the same lines further down are what CommonMark
    /// says they are.
    #[test]
    fn frontmatter_is_only_at_the_very_top() {
        assert_eq!(
            shape("---\ntitle: x\n---\ntext\n"),
            "frontmatter 0..17\nparagraph 17..22\n"
        );
        // Blank lines inside it, `...` as its last line, and spaces after the dashes.
        assert_eq!(
            shape("--- \na: b\n\nc: d\n...  \ntext\n"),
            "frontmatter 0..22\nparagraph 22..27\n"
        );
        assert_eq!(
            shape("\u{feff}---\r\na: b\r\n---\r\n"),
            "frontmatter 3..19\n"
        );
        // Further down, and under a blank line: a rule, and a heading underlined with dashes.
        assert_eq!(
            shape("# h\n\n---\nlater: x\n---\n"),
            "heading(1) 0..4\nrule 5..9\nheading(2) 9..22\n"
        );
        assert_eq!(
            shape("\n---\ntitle: a\n---\n"),
            "rule 1..5\nheading(2) 5..18\n"
        );
        // Nothing between the two lines, no second line, more than three dashes: no frontmatter.
        assert_eq!(
            shape("---\n---\ntext\n"),
            "rule 0..4\nrule 4..8\nparagraph 8..13\n"
        );
        assert_eq!(
            shape("---\ntitle: a\n\ntext\n"),
            "rule 0..4\nparagraph 4..13\nparagraph 14..19\n"
        );
        assert_eq!(shape("----\na: b\n---\n"), "rule 0..5\nheading(2) 5..14\n");
        for text in [
            "---\na: b\n---\ntext\n",
            "--- \na: b\n\nc: d\n...  \ntext\n",
            "---\n---\n",
        ] {
            assert_eq!(put_together(text), text);
        }
    }

    #[test]
    fn every_kind_of_line_ending_ends_a_line_of_a_block() {
        assert_eq!(
            shape("one\r\ntwo\r\n\r\nthree"),
            "paragraph 0..10\nparagraph 12..17\n"
        );
        assert_eq!(
            shape("one\rtwo\r\rthree"),
            "paragraph 0..8\nparagraph 9..14\n"
        );
    }

    /// Protects T1: a byte-order mark is in the first gap and never in a block, and the
    /// heading after it is still a heading.
    #[test]
    fn a_byte_order_mark_is_in_the_first_gap() {
        assert_eq!(shape("\u{feff}# h\n"), "heading(1) 3..7\n");
        let parsed = parse("\u{feff}# h\n");
        assert_eq!(parsed.gaps(7), vec![0..3, 7..7]);
        assert_eq!(parse("\u{feff}").gaps(3), vec![0..3]);
        assert_eq!(shape("\u{feff}  \n# h\n"), "heading(1) 6..10\n");
    }

    /// Protects the count of gaps: a text with no block is one gap that holds all of it.
    #[test]
    fn a_text_with_no_block_is_one_gap() {
        assert_eq!(parse("").gaps(0), vec![0..0]);
        assert_eq!(parse("\n \n").gaps(3), vec![0..3]);
        assert!(parse("\n \n").blocks.is_empty());
    }

    /// Protects what later phases rely on (the pitfall of the brief): the ranges of blocks
    /// inside a table, a nested list, a quote with a lazy line and a footnote, as the parser
    /// reports them. A change of the parser that moves one fails here.
    #[test]
    fn the_ranges_of_blocks_inside_a_block_are_the_parsers() {
        assert_eq!(
            shape("| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nafter\n"),
            "table 0..40\n  table_head 0..10\n    table_cell 1..4\n    table_cell 5..8\n  \
             table_row 20..30\n    table_cell 21..24\n    table_cell 25..28\n  \
             table_row 30..40\n    table_cell 31..34\n    table_cell 35..38\nparagraph 41..47\n"
        );
        assert_eq!(
            shape("- one\n  - two\n    more\n  - three\n- four\n\n  para in four\n"),
            "list 0..56\n  list_item 0..33\n    paragraph 2..6\n    list 8..33\n      \
             list_item 8..23\n      list_item 25..33\n  list_item 33..56\n    \
             paragraph 35..40\n    paragraph 43..56\n"
        );
        // The paragraph in the quote holds the lazy line; the item holds its lazy line too.
        assert_eq!(
            shape("> quote\nlazy\n\n- item\nlazy item\n"),
            "quote 0..13\n  paragraph 2..13\nlist 14..31\n  list_item 14..31\n"
        );
        assert_eq!(
            shape("Title\n===\n\nnext\n"),
            "heading(1) 0..10\nparagraph 11..16\n"
        );
        assert_eq!(
            shape("text[^1]\n\n[^1]: note\n    continued\n\nafter\n"),
            "paragraph 0..9\nfootnote_definition 10..35\n  paragraph 16..35\nparagraph 36..42\n"
        );
        // The first list ends before the blank line; so does its last item, cut at its parent.
        assert_eq!(
            shape("1. a\n2. b\n\n3) c\n"),
            "list 0..10\n  list_item 0..5\n  list_item 5..10\nlist 11..16\n  list_item 11..16\n"
        );
        assert_eq!(
            shape("<details>\n<summary>s</summary>\n\ninside\n\n</details>\n"),
            "html 0..31\nparagraph 32..39\nhtml 40..51\n"
        );
    }

    /// Protects the pitfall of the brief: a link definition at the top level is a block, one
    /// for each; one inside a quote is not; a second definition of a name is a `source` block.
    #[test]
    fn link_definitions_are_blocks() {
        assert_eq!(
            shape("[a]: http://x\n[b]: <http://y> \"t\"\n\ntext [a]\n\n> [q]: http://q\n"),
            "link_definition 0..14\nlink_definition 14..34\nparagraph 35..44\nquote 45..61\n"
        );
        assert_eq!(
            shape("[a]: /x\n[a]: /y\n"),
            "link_definition 0..8\nsource 8..16\n"
        );
    }

    fn quotes(levels: usize) -> String {
        format!("{}x\n", "> ".repeat(levels))
    }

    /// The kinds on the way down from the first top-level block, taking the first block inside
    /// each time.
    fn way_down(text: &str) -> Vec<Block> {
        let mut way = Vec::new();
        let mut blocks = parse(text).blocks;
        while !blocks.is_empty() {
            let first = blocks.swap_remove(0);
            blocks = first.blocks.clone();
            way.push(first);
        }
        way
    }

    /// Protects T9 and the owner's decision of 2026-12-29: nesting past 100 levels does not
    /// refuse the document. What would be at level 101 is one `too_deep` block with the code
    /// `nesting_too_deep`, and the rest of the document is as it would be.
    #[test]
    fn what_is_nested_too_deep_is_one_block_shown_as_source() {
        assert_eq!(NESTING_LIMIT, 100);
        // 99 quotes and the paragraph in them: 100 levels.
        let within = way_down(&quotes(99));
        assert_eq!(within.len(), 100);
        assert_eq!(within[99].kind, BlockKind::Paragraph);
        assert!(within.iter().all(|block| block.code().is_none()));

        for levels in [100, 101, 5000] {
            let text = format!("{}\nafter\n", quotes(levels));
            let way = way_down(&text);
            assert_eq!(way.len(), 101, "{levels}");
            assert!(
                way[..100]
                    .iter()
                    .all(|block| block.kind == BlockKind::Quote)
            );
            assert_eq!(way[100].kind, BlockKind::TooDeep);
            assert_eq!(way[100].code(), Some("nesting_too_deep"));
            assert!(way[100].blocks.is_empty());
            assert_eq!(way[100].range.start, 200, "{levels}");
            assert_eq!(way[100].range.end, levels * 2 + 2, "{levels}");
            let parsed = parse(&text);
            assert_eq!(parsed.blocks.len(), 2);
            assert_eq!(parsed.blocks[1].kind, BlockKind::Paragraph);
            assert_eq!(put_together(&text), text);
        }

        // A rule is a block like any other (finding 8 of the review of 0.1.2): in 99 quotes
        // it is at level 100 and a rule; in a hundred it would be at level 101, and is one
        // block that is too deep.
        let rule_in = |levels: usize| format!("{}---\n\nafter\n", "> ".repeat(levels));
        let within = way_down(&rule_in(99));
        assert_eq!(within.len(), 100);
        assert_eq!(within[99].kind, BlockKind::Rule);
        assert!(within.iter().all(|block| block.code().is_none()));
        let way = way_down(&rule_in(100));
        assert_eq!(way.len(), 101);
        assert_eq!(way[100].kind, BlockKind::TooDeep);
        assert_eq!(way[100].code(), Some("nesting_too_deep"));
        assert_eq!(
            way[100].range,
            within[99].range.start + 2..within[99].range.end + 2
        );
        assert_eq!(parse(&rule_in(100)).blocks.len(), 2);
        assert_eq!(put_together(&rule_in(100)), rule_in(100));
    }

    /// Protects the count of levels: every kind counts, so fifty lists inside each other, each
    /// with its item, reach level 100.
    #[test]
    fn a_list_and_its_item_are_two_levels() {
        let lists = |count: usize| {
            (0..count)
                .map(|level| format!("{}- x\n", "  ".repeat(level)))
                .collect::<String>()
        };
        let fifty = way_down(&lists(50));
        assert_eq!(fifty.len(), 100);
        assert!(fifty.iter().all(|block| block.code().is_none()));
        let more = way_down(&lists(51));
        assert_eq!(more.len(), 101);
        assert_eq!(more[100].kind, BlockKind::TooDeep);
    }

    fn fingerprint_of(text: &str, kind: BlockKind) -> Fingerprint {
        let parsed = parse(text);
        let at = parsed
            .blocks
            .iter()
            .position(|block| block.kind == kind)
            .unwrap_or_else(|| panic!("{text:?} has no {}", kind.name()));
        parsed.fingerprints[at]
    }

    /// Protects the pitfall of the brief: a block whose bytes are the same is not the same
    /// block when the link definition it uses is another, is gone, or appears.
    #[test]
    fn a_fingerprint_follows_the_link_definitions_a_block_uses() {
        // The fingerprint of the paragraph that starts with "see".
        let paragraph = |text: &str| {
            let parsed = parse(text);
            let at = parsed
                .blocks
                .iter()
                .position(|block| text[block.range.clone()].starts_with("see"))
                .unwrap_or_else(|| panic!("{text:?} has no such paragraph"));
            parsed.fingerprints[at]
        };
        let with = paragraph("see [a] and [b][A]\n\n[a]: /x\n");
        assert_eq!(
            with,
            paragraph("more\n\nsee [a] and [b][A]\n\n[A]: /x\n\n# h\n")
        );
        assert_ne!(with, paragraph("see [a] and [b][A]\n\n[a]: /y\n"));
        assert_ne!(with, paragraph("see [a] and [b][A]\n\n[a]: /x \"title\"\n"));
        assert_ne!(with, paragraph("see [a] and [b][A]\n"));
        // A name with no definition yet is a name the block depends on all the same.
        assert_ne!(paragraph("see [c]\n"), paragraph("see [c]\n\n[c]: /x\n"));
        // Another name's definition changes nothing for this block.
        assert_eq!(
            with,
            paragraph("see [a] and [b][A]\n\n[a]: /x\n\n[z]: /z\n")
        );
    }

    /// Protects what makes two blocks the same (findings 4 and 5 of the review of 0.1.2): the
    /// kind is part of it. The line `[a]: /y` is a `source` block after another definition of
    /// `a`, and a `link_definition` by itself: the same bytes, two kinds, two fingerprints.
    #[test]
    fn the_same_bytes_as_another_kind_of_block_are_another_block() {
        let second = parse("[a]: /x\n[a]: /y\n");
        assert_eq!(second.blocks[1].kind, BlockKind::Source);
        assert_eq!(second.blocks[1].range, 8..16);
        let alone = parse("[a]: /y\n");
        assert_eq!(alone.blocks[0].kind, BlockKind::LinkDefinition);
        assert_eq!(alone.blocks[0].range, 0..8);
        assert_ne!(second.fingerprints[1], alone.fingerprints[0]);
    }

    /// Protects the pitfall of the brief (finding 3 of the review of 0.1.2): a name stands for
    /// what the parser says it stands for. The parser folds case, so `ẞ` and `SS` are one name;
    /// it allows a space and an escaped bracket in the name of a footnote.
    #[test]
    fn a_fingerprint_follows_a_name_as_the_parser_compares_it() {
        let first = |text: &str| parse(text).fingerprints[0];
        // A link: `[ẞ]` is linked to the definition of `SS`, so its address is the block's.
        assert_ne!(
            first("see [ẞ]\n\n[SS]: /x\n"),
            first("see [ẞ]\n\n[SS]: /y\n")
        );
        assert_ne!(first("see [ẞ]\n\n[SS]: /x\n"), first("see [ẞ]\n"));
        assert_eq!(
            first("see [ẞ]\n\n[SS]: /x\n"),
            first("see [ẞ]\n\n[ss]: /x\n\nmore\n")
        );
        // A footnote: `[^ẞ]` refers to the definition of `SS`.
        assert_ne!(
            first("x[^ẞ]\n\npara\n\n[^SS]: note\n"),
            first("x[^ẞ]\n\npara\n")
        );
        // A footnote whose name holds a space, and one whose name holds an escaped bracket.
        for name in ["a b", "a\\]b"] {
            let defined = format!("x[^{name}]\n\npara\n\n[^{name}]: note\n");
            let parsed = parse(&defined);
            assert_eq!(
                parsed.blocks[2].kind,
                BlockKind::FootnoteDefinition,
                "{name}"
            );
            assert_ne!(
                parsed.fingerprints[0],
                first(&format!("x[^{name}]\n\npara\n")),
                "{name}"
            );
        }
        // A no-break space is no space for the parser: these are two names, and each block
        // follows its own.
        let two_names = |x: &str, y: &str| {
            let parsed = parse(&format!(
                "see [a b]\n\nand [a\u{a0}b]\n\n[a b]: {x}\n\n[a\u{a0}b]: {y}\n"
            ));
            (parsed.fingerprints[0], parsed.fingerprints[1])
        };
        assert_eq!(two_names("/x", "/y").0, two_names("/x", "/z").0);
        assert_ne!(two_names("/x", "/y").1, two_names("/x", "/z").1);
        assert_ne!(two_names("/x", "/y").0, two_names("/w", "/y").0);
        assert_eq!(two_names("/x", "/y").1, two_names("/w", "/y").1);
    }

    /// Protects determinism (finding 3 of the review of 0.1.2): nothing in a fingerprint is
    /// random. The parser hands its link definitions over in an order that differs from one
    /// parse to the next; two hundred parses of one text give one answer all the same.
    #[test]
    fn a_text_parsed_again_gives_the_same_fingerprints() {
        let text = "see [a b]\n\n[a b]: /x\n\n[a\u{a0}b]: /y\n\n[c]: /c\n\n[d]: /d\n";
        let once = parse(text);
        assert_eq!(once.blocks.len(), 5);
        for _ in 0..200 {
            assert_eq!(parse(text), once);
        }
    }

    /// Protects what a block depends on (finding 3 of the review of 0.1.2): it is what the
    /// parser reports and nothing wider. `[^name]` inside code is code, and a link written
    /// with its address depends on no definition.
    #[test]
    fn a_fingerprint_follows_nothing_the_parser_does_not_report() {
        let first = |text: &str| parse(text).fingerprints[0];
        assert_eq!(
            first("code `[^a]` here\n\nmore\n"),
            first("code `[^a]` here\n\nmore[^a]\n\n[^a]: note\n")
        );
        assert_eq!(
            first("    [^a] and [b]\n\nmore\n"),
            first("    [^a] and [b]\n\nmore[^a]\n\n[^a]: note\n\n[b]: /b\n")
        );
        assert_eq!(
            first("see [b](/here)\n\nmore\n"),
            first("see [b](/here)\n\nmore\n\n[b]: /b\n")
        );
        // An empty title is no title.
        assert_eq!(
            first("see [b]\n\n[b]: /b\n"),
            first("see [b]\n\n[b]: /b \"\"\n")
        );
    }

    /// Protects the pitfall of the brief: a block whose bytes are the same is not the same
    /// block when a footnote it names gets a definition, loses it, or gets another number.
    #[test]
    fn a_fingerprint_follows_the_footnotes_a_block_names() {
        let first = |text: &str| parse(text).fingerprints[0];
        let defined = first("p[^a]\n\nq[^b]\n\n[^a]: one\n\n[^b]: two\n");
        assert_ne!(defined, first("p[^a]\n\nq[^b]\n\n[^b]: two\n"));
        assert_eq!(
            defined,
            first("p[^a]\n\nq[^b]\n\n[^a]: other words\n\n[^b]: two\n")
        );
        // With `[^b]` used first, the footnote `a` is number 2 and no longer number 1.
        let renumbered = parse("z[^b]\n\np[^a]\n\nq[^b]\n\n[^a]: one\n\n[^b]: two\n");
        assert_ne!(defined, renumbered.fingerprints[1]);
        // The definition is shown with its number, so it is another block too.
        assert_ne!(
            fingerprint_of(
                "p[^a]\n\nq[^b]\n\n[^a]: one\n\n[^b]: two\n",
                BlockKind::FootnoteDefinition
            ),
            fingerprint_of(
                "z[^b]\n\np[^a]\n\nq[^b]\n\n[^a]: one\n\n[^b]: two\n",
                BlockKind::FootnoteDefinition
            )
        );
    }

    /// Protects "The names of headings" in the profile: every heading has its name, made from
    /// what it reads as, and the second of two equal names gets a number.
    #[test]
    fn every_heading_has_its_name() {
        let parsed = parse(
            "# The *Budget* `2027` [here](x.md) ![a deer](deer.png)\n\n> ## Budget\n\n- item\n\n  ### Budget\n\nBudget\n===\n",
        );
        let found: Vec<(u8, &str, &str, usize)> = parsed
            .headings
            .iter()
            .map(|heading| {
                (
                    heading.level,
                    heading.text.as_str(),
                    heading.name.as_str(),
                    heading.at,
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (1, "The Budget 2027 here ", "the-budget-2027-here-", 0),
                (2, "Budget", "budget", 58),
                (3, "Budget", "budget-1", 79),
                (1, "Budget", "budget-2", 91),
            ]
        );
    }

    /// Protects the comparison of two lists of blocks: a heading whose bytes are the same is
    /// another block when a heading above it takes its name.
    #[test]
    fn a_fingerprint_follows_the_name_of_a_heading() {
        let alone = parse("text\n\n## Budget\n");
        let second = parse("## Budget\n\ntext\n\n## Budget\n");
        assert_eq!(alone.fingerprints[0], second.fingerprints[1]);
        assert_eq!(alone.fingerprints[1], second.fingerprints[0]);
        assert_ne!(alone.fingerprints[1], second.fingerprints[2]);
        // A heading inside a quote counts, and the quote is another block for it.
        let quoted = parse("> ## Budget\n\n## Budget\n");
        assert_ne!(alone.fingerprints[1], quoted.fingerprints[1]);
        assert_ne!(
            parse("> ## Budget\n").fingerprints[0],
            parse("## Budget\n\n> ## Budget\n").fingerprints[1]
        );
    }

    /// Protects "Footnotes" in the profile: a footnote's place in the order of first use can
    /// be asked by its name, as the parser compares names.
    #[test]
    fn the_place_of_a_footnote_can_be_asked() {
        let parsed = parse("z[^B]\n\np[^a]\n\n[^a]: one\n\n[^b]: two\n\n[^c]: three\n");
        assert_eq!(parsed.footnotes.place("b"), Some(0));
        assert_eq!(parsed.footnotes.place("A"), Some(1));
        assert_eq!(parsed.footnotes.place("c"), None);
    }

    /// Protects "What is left alone" in the profile: nothing between two dollar signs is read
    /// as emphasis, and `[[Page]]` is a link, so neither depends on a definition.
    #[test]
    fn math_and_wikilinks_are_the_parsers() {
        let events = |text: &str| -> Vec<String> {
            Parser::new_ext(text, options())
                .map(|event| format!("{event:?}"))
                .collect()
        };
        let math = events("$x*y$ and $z*w$\n").join(" ");
        assert!(
            math.contains("InlineMath") && !math.contains("Emphasis"),
            "{math}"
        );
        let link = events("[[Page]]\n").join(" ");
        assert!(link.contains("WikiLink"), "{link}");
        // A wikilink resolves to no definition: a definition of its name does not change it.
        assert_eq!(
            parse("[[Page]]\n").fingerprints[0],
            parse("[[Page]]\n\n[Page]: /x\n").fingerprints[0]
        );
    }
}
