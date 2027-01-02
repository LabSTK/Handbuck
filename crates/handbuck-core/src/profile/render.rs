//! A document's blocks as HTML that is safe to put on a page. See "What the core hands to the
//! interface" in `docs/spec/markdown-profile.md`.
//!
//! The core writes every tag itself. Text of the document is written escaped, raw HTML goes
//! through [`super::html`], and no `id`, `class`, `style` or `src` is ever written.

use std::ops::Range;

use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, LinkType, Parser, Tag, TagEnd,
};

use super::addresses::{self, Kind, Use};
use super::frontmatter::{self, Value};
use super::html::{self, Effect, Open};
use super::{ImageTitle, Piece, RUN_LIMIT, Settings, Spot, escape};
use crate::document::{
    BlockKind, NESTING_LIMIT, Parsed, closes_a_block, kind_of, options, parsed_from, units_in,
};

/// The pieces of a document: each is one top-level block, or a run of them that belong
/// together, by the indexes of its blocks. They cover every top-level block, in order.
pub(crate) fn pieces_of(text: &str, parsed: &Parsed) -> Vec<Range<usize>> {
    let blocks = &parsed.blocks;
    // What each top-level block of HTML opens and closes, read once.
    let effects: Vec<Option<Vec<Effect>>> = blocks
        .iter()
        .map(|block| {
            (block.kind == BlockKind::Html).then(|| html::effects(&text[block.range.clone()]))
        })
        .collect();
    // The blocks looked at for runs that were not found are counted, so that a document built
    // of tags nobody closes costs no more than its size allows.
    let mut looks_left = 1_000_000 + 16 * blocks.len();
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < blocks.len() {
        let mut end = at + 1;
        if let (Some(effect), true) = (&effects[at], looks_left > 0) {
            let mut open = Open::default();
            html::apply(effect, &mut open);
            if !open.tags.is_empty() {
                let last = blocks.len().min(at + RUN_LIMIT);
                let closed = (at + 1..last).find(|later| {
                    effects[*later].as_ref().is_some_and(|effect| {
                        html::apply(effect, &mut open);
                        open.tags.is_empty()
                    })
                });
                match closed {
                    Some(closed) => end = closed + 1,
                    None => looks_left = looks_left.saturating_sub(last - at),
                }
            }
        }
        pieces.push(at..end);
        at = end;
    }
    pieces
}

/// Writes an attribute of the core's own, with its value escaped.
fn attribute(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    escape::text(out, value);
    out.push('"');
}

/// An image whose description is being gathered.
struct Image {
    address: String,
    local: bool,
    title: String,
    description: String,
    /// The tags open inside it, itself counted.
    depth: usize,
}

/// The state of writing one piece.
struct Writer<'a> {
    text: &'a str,
    parsed: &'a Parsed,
    settings: &'a Settings,
    out: String,
    spots: Vec<Spot>,
    /// The raw tags that are open, for the piece and for each Markdown tag open inside it,
    /// innermost last. A raw tag is closed at the latest where the Markdown it was opened in
    /// ends.
    raw: Vec<Open>,
    /// The top-level block being written, and where it starts.
    block: usize,
    /// How many blocks are open inside the top-level block, itself counted.
    depth: usize,
    /// While something is passed over: the tags open inside it, itself counted.
    passing: usize,
    html_block: Option<String>,
    in_code: bool,
    image: Option<Image>,
    /// Where the `>` of each open `<li>` stands, innermost last.
    items: Vec<usize>,
    /// Where the open paragraph starts, what was written in it, and the one image with a
    /// title that may become a figure.
    paragraph: usize,
    things_in_paragraph: usize,
    figure: Option<String>,
    alignments: Vec<Alignment>,
    column: usize,
    in_head: bool,
    body_open: bool,
}

impl<'a> Writer<'a> {
    fn new(text: &'a str, parsed: &'a Parsed, settings: &'a Settings, block: usize) -> Self {
        Self {
            text,
            parsed,
            settings,
            out: String::new(),
            spots: Vec::new(),
            raw: vec![Open::default()],
            block,
            depth: 0,
            passing: 0,
            html_block: None,
            in_code: false,
            image: None,
            items: Vec::new(),
            paragraph: 0,
            things_in_paragraph: 0,
            figure: None,
            alignments: Vec::new(),
            column: 0,
            in_head: false,
            body_open: false,
        }
    }

    /// Opens a tag of the core's own. Raw tags opened inside it are closed where it ends.
    fn open(&mut self, tag: &str) {
        self.out.push_str(tag);
        self.raw.push(Open::default());
    }

    fn close(&mut self, tag: &str) {
        if self.raw.len() > 1
            && let Some(mut open) = self.raw.pop()
        {
            html::close_all(&mut self.out, &mut open);
        }
        self.out.push_str(tag);
    }

    fn attribute(&mut self, name: &str, value: &str) {
        attribute(&mut self.out, name, value);
    }

    /// Raw HTML, through the allowed list, into the innermost tag that is open.
    fn raw_html(&mut self, html: &str, block: bool) {
        let mut names = Vec::new();
        if let Some(open) = self.raw.last_mut() {
            html::write(&mut self.out, html, block, open, &mut names);
        }
        let block = self.block;
        self.spots
            .extend(names.into_iter().map(|name| Spot { name, block }));
    }

    /// A part of the document as the characters it is written with.
    fn as_text(&mut self, range: Range<usize>) {
        escape::text(&mut self.out, &self.text[range]);
    }

    /// A part of the document as its source, in a fixed-width face, without its last line
    /// ending.
    fn source(&mut self, range: Range<usize>, code: Option<&str>) {
        self.out.push_str("<pre data-source");
        if let Some(code) = code {
            self.out.push_str("=\"");
            escape::text(&mut self.out, code);
            self.out.push('"');
        }
        self.out.push('>');
        let source = self.text[range].trim_end_matches(['\n', '\r']);
        escape::text(&mut self.out, source);
        self.out.push_str("</pre>");
    }

    /// A top-level block that the parser reports nothing for.
    fn block_without_events(&mut self, index: usize) {
        let block = &self.parsed.blocks[index];
        match block.kind {
            BlockKind::LinkDefinition => {}
            BlockKind::Frontmatter => match frontmatter::read(&self.text[block.range.clone()]) {
                None => self.source(block.range.clone(), None),
                Some(settings) => {
                    self.out.push_str("<dl data-frontmatter>");
                    for (name, value) in settings {
                        self.out.push_str("<dt>");
                        escape::text(&mut self.out, &name);
                        self.out.push_str("</dt>");
                        let values = match value {
                            Value::One(value) => vec![value],
                            Value::Many(values) if values.is_empty() => vec![String::new()],
                            Value::Many(values) => values,
                        };
                        for value in values {
                            self.out.push_str("<dd>");
                            escape::text(&mut self.out, &value);
                            self.out.push_str("</dd>");
                        }
                    }
                    self.out.push_str("</dl>");
                }
            },
            _ => self.source(block.range.clone(), None),
        }
    }

    fn image(&mut self, image: Image) {
        let mut tag = String::from("<img");
        let name = if image.local {
            "data-local"
        } else {
            "data-remote"
        };
        attribute(&mut tag, name, &image.address);
        attribute(&mut tag, "alt", &image.description);
        if self.settings.image_title == ImageTitle::Caption && !image.title.is_empty() {
            let mut figure = format!("<figure>{tag}><figcaption>");
            escape::text(&mut figure, &image.title);
            figure.push_str("</figcaption></figure>");
            self.figure = Some(figure);
        }
        if !image.title.is_empty() {
            attribute(&mut tag, "title", &image.title);
        }
        tag.push('>');
        self.out.push_str(&tag);
        self.things_in_paragraph += 1;
    }

    fn start(&mut self, tag: Tag<'_>, range: Range<usize>) {
        if kind_of(&tag).is_some() {
            if self.depth >= NESTING_LIMIT {
                self.source(range, Some("nesting_too_deep"));
                self.passing = 1;
                return;
            }
            self.depth += 1;
        }
        self.things_in_paragraph += 1;
        match tag {
            Tag::Paragraph => {
                self.paragraph = self.out.len();
                self.things_in_paragraph = 0;
                self.figure = None;
                self.open("<p>");
            }
            Tag::Heading { level, .. } => {
                let headings = &self.parsed.headings;
                let at = headings.partition_point(|heading| heading.at < range.start);
                let name = headings
                    .get(at)
                    .filter(|heading| heading.at == range.start)
                    .map_or("", |heading| heading.name.as_str())
                    .to_string();
                self.out.push_str(&format!("<h{}", level as u8));
                self.attribute("data-name", &name);
                self.open(">");
            }
            Tag::BlockQuote(kind) => {
                self.out.push_str("<blockquote");
                if let Some(kind) = kind {
                    let kind = match kind {
                        BlockQuoteKind::Note => "note",
                        BlockQuoteKind::Tip => "tip",
                        BlockQuoteKind::Important => "important",
                        BlockQuoteKind::Warning => "warning",
                        BlockQuoteKind::Caution => "caution",
                    };
                    self.attribute("data-callout", kind);
                }
                self.open(">");
            }
            Tag::CodeBlock(kind) => {
                self.out.push_str("<pre");
                if let CodeBlockKind::Fenced(after_the_fence) = &kind
                    && let Some(language) = after_the_fence.split_whitespace().next()
                {
                    if language == "mermaid" {
                        self.attribute("data-diagram", language);
                    } else {
                        self.attribute("data-language", language);
                    }
                }
                self.out.push_str("><code>");
                self.in_code = true;
            }
            Tag::HtmlBlock => self.html_block = Some(String::new()),
            Tag::List(Some(1)) => self.open("<ol>"),
            Tag::List(Some(first)) => {
                self.out.push_str("<ol");
                self.attribute("start", &first.to_string());
                self.open(">");
            }
            Tag::List(None) => self.open("<ul>"),
            Tag::Item => {
                self.items.push(self.out.len() + 3);
                self.open("<li>");
            }
            Tag::FootnoteDefinition(name) => {
                let number = self
                    .parsed
                    .footnotes
                    .place(&name)
                    .map_or(String::new(), |place| (place + 1).to_string());
                self.out.push_str("<div");
                self.attribute("data-footnote-note", &number);
                self.open(">");
            }
            Tag::Table(alignments) => {
                self.alignments = alignments;
                self.body_open = false;
                self.open("<table>");
            }
            Tag::TableHead => {
                self.in_head = true;
                self.column = 0;
                self.open("<thead><tr>");
            }
            Tag::TableRow => {
                if !self.body_open {
                    self.out.push_str("<tbody>");
                    self.body_open = true;
                }
                self.column = 0;
                self.open("<tr>");
            }
            Tag::TableCell => {
                self.out.push_str(if self.in_head { "<th" } else { "<td" });
                let alignment = match self.alignments.get(self.column) {
                    Some(Alignment::Left) => Some("left"),
                    Some(Alignment::Center) => Some("center"),
                    Some(Alignment::Right) => Some("right"),
                    _ => None,
                };
                if let Some(alignment) = alignment {
                    self.attribute("align", alignment);
                }
                self.open(">");
            }
            Tag::Emphasis => self.open("<em>"),
            Tag::Strong => self.open("<strong>"),
            Tag::Strikethrough => self.open("<del>"),
            Tag::Link {
                link_type: LinkType::WikiLink { .. },
                dest_url,
                ..
            } => {
                self.out.push_str("<a");
                self.attribute("data-wikilink", &dest_url);
                self.open(">");
            }
            Tag::Link {
                link_type,
                dest_url,
                title,
                ..
            } => {
                let address = if link_type == LinkType::Email {
                    format!("mailto:{dest_url}")
                } else {
                    dest_url.to_string()
                };
                let address = addresses::trimmed(&address);
                if addresses::kind(address, Use::Link) == Kind::NotAllowed {
                    self.as_text(range);
                    self.passing = 1;
                    return;
                }
                self.out.push_str("<a");
                self.attribute("href", address);
                if !title.is_empty() {
                    self.attribute("title", &title);
                }
                self.open(">");
            }
            Tag::Image {
                link_type,
                dest_url,
                title,
                ..
            } => {
                let address = addresses::trimmed(&dest_url);
                let kind = addresses::kind(address, Use::Image);
                // `![[Page]]` would show one document inside another, which is not in the
                // profile.
                if kind == Kind::NotAllowed || matches!(link_type, LinkType::WikiLink { .. }) {
                    self.as_text(range);
                    self.passing = 1;
                    return;
                }
                self.things_in_paragraph -= 1;
                self.image = Some(Image {
                    address: address.to_string(),
                    local: kind == Kind::Relative,
                    title: title.to_string(),
                    description: String::new(),
                    depth: 1,
                });
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        if closes_a_block(&tag) {
            self.depth = self.depth.saturating_sub(1);
        }
        match tag {
            TagEnd::Paragraph => {
                match self.figure.take() {
                    Some(figure) if self.things_in_paragraph == 1 => {
                        self.close("");
                        self.out.truncate(self.paragraph);
                        self.out.push_str(&figure);
                    }
                    _ => self.close("</p>"),
                }
                self.things_in_paragraph = 0;
            }
            TagEnd::Heading(level) => self.close(&format!("</h{}>", level as u8)),
            TagEnd::BlockQuote(_) => self.close("</blockquote>"),
            TagEnd::CodeBlock => {
                self.in_code = false;
                self.out.push_str("</code></pre>");
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html_block.take() {
                    self.raw_html(html.trim_end_matches(['\n', '\r']), true);
                }
            }
            TagEnd::List(true) => self.close("</ol>"),
            TagEnd::List(false) => self.close("</ul>"),
            TagEnd::Item => {
                self.items.pop();
                self.close("</li>");
            }
            TagEnd::FootnoteDefinition => self.close("</div>"),
            TagEnd::Table => {
                let end = if self.body_open {
                    "</tbody></table>"
                } else {
                    "</table>"
                };
                self.close(end);
            }
            TagEnd::TableHead => {
                self.in_head = false;
                self.close("</tr></thead>");
            }
            TagEnd::TableRow => self.close("</tr>"),
            TagEnd::TableCell => {
                self.column += 1;
                self.close(if self.in_head { "</th>" } else { "</td>" });
            }
            TagEnd::Emphasis => self.close("</em>"),
            TagEnd::Strong => self.close("</strong>"),
            TagEnd::Strikethrough => self.close("</del>"),
            TagEnd::Link => self.close("</a>"),
            _ => {}
        }
    }

    fn event(&mut self, event: Event<'_>, range: Range<usize>) {
        if self.passing > 0 {
            match event {
                Event::Start(_) => self.passing += 1,
                Event::End(_) => self.passing -= 1,
                _ => {}
            }
            return;
        }
        if let Some(image) = self.image.as_mut() {
            match event {
                Event::Start(_) => image.depth += 1,
                Event::End(_) => image.depth -= 1,
                Event::Text(words) | Event::Code(words) => image.description.push_str(&words),
                Event::InlineMath(_) | Event::DisplayMath(_) => {
                    image.description.push_str(&self.text[range]);
                }
                Event::SoftBreak | Event::HardBreak => image.description.push(' '),
                _ => {}
            }
            if image.depth == 0
                && let Some(image) = self.image.take()
            {
                self.image(image);
            }
            return;
        }
        match event {
            Event::Start(tag) => return self.start(tag, range),
            Event::End(tag) => return self.end(tag),
            Event::Html(html) => match self.html_block.as_mut() {
                Some(block) => block.push_str(&html),
                None => self.raw_html(&html, true),
            },
            Event::Text(words) => escape::text(&mut self.out, &words),
            Event::Code(words) => {
                self.out.push_str("<code>");
                escape::text(&mut self.out, &words);
                self.out.push_str("</code>");
            }
            Event::InlineMath(_) | Event::DisplayMath(_) => {
                let display = matches!(event, Event::DisplayMath(_));
                self.out.push_str(if display {
                    "<span data-math=\"display\">"
                } else {
                    "<span data-math>"
                });
                self.as_text(range);
                self.out.push_str("</span>");
            }
            Event::InlineHtml(html) => self.raw_html(&html, false),
            Event::FootnoteReference(name) => {
                let number = self
                    .parsed
                    .footnotes
                    .place(&name)
                    .map_or(String::new(), |place| (place + 1).to_string());
                self.out.push_str("<sup");
                self.attribute("data-footnote", &number);
                self.out.push('>');
                self.out.push_str(&number);
                self.out.push_str("</sup>");
            }
            Event::SoftBreak => self.out.push('\n'),
            Event::HardBreak => self.out.push_str("<br>\n"),
            Event::Rule if self.depth >= NESTING_LIMIT => {
                self.source(range, Some("nesting_too_deep"));
            }
            Event::Rule => self.out.push_str("<hr>"),
            Event::TaskListMarker(done) => {
                if let Some(at) = self.items.last().copied() {
                    let start = self.parsed.blocks[self.block].range.start;
                    let place = units_in(&self.text[start..range.start]);
                    let state = if done { "done" } else { "open" };
                    let attributes = format!(" data-task=\"{state}\" data-task-at=\"{place}\"");
                    self.out.insert_str(at, &attributes);
                    if self.paragraph > at {
                        self.paragraph += attributes.len();
                    }
                }
                self.out.push_str(if done {
                    "<input type=\"checkbox\" disabled checked>"
                } else {
                    "<input type=\"checkbox\" disabled>"
                });
            }
        }
        self.things_in_paragraph += 1;
    }

    /// Ends the piece: whatever is still open is closed.
    fn finish(mut self) -> (String, Vec<Spot>) {
        while self.raw.len() > 1 {
            self.close("");
        }
        if let Some(open) = self.raw.last_mut() {
            html::close_all(&mut self.out, open);
        }
        (self.out, self.spots)
    }
}

/// The pieces of a document that hold a block of `wanted`, as HTML, and the spots in them.
pub(crate) fn render(
    text: &str,
    parsed: &Parsed,
    settings: &Settings,
    wanted: Range<usize>,
) -> (Vec<Piece>, Vec<Spot>) {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut spots: Vec<Spot> = Vec::new();
    let ranges: Vec<Range<usize>> = pieces_of(text, parsed)
        .into_iter()
        .filter(|piece| piece.start < wanted.end && wanted.start < piece.end)
        .collect();
    let (Some(first), Some(last)) = (ranges.first(), ranges.last()) else {
        return (pieces, spots);
    };
    let blocks = &parsed.blocks;
    let from = blocks[first.start].range.start;
    let until = blocks[last.end - 1].range.end;
    // The parser is given what it was given when the blocks were found.
    let body = parsed_from(text);

    // The writer of the piece `pieces.len()`, once something was written for it, and the next
    // block of that piece that nothing was written for yet.
    let mut writing: Option<(Writer<'_>, usize)> = None;
    let begin = |piece: usize| {
        let first = ranges[piece].start;
        (Writer::new(text, parsed, settings, first), first)
    };
    // Ends every piece before `piece`: the blocks of each that the parser reports nothing for
    // are written, and whatever is open is closed.
    let mut end_before = |piece: usize, writing: &mut Option<(Writer<'_>, usize)>| {
        while pieces.len() < piece {
            let at = pieces.len();
            let (mut writer, next) = writing.take().unwrap_or_else(|| begin(at));
            for block in next..ranges[at].end {
                writer.block = block;
                writer.block_without_events(block);
            }
            let (html, found) = writer.finish();
            pieces.push(Piece {
                blocks: ranges[at].clone(),
                html,
            });
            spots.extend(found);
        }
    };
    let mut block = first.start;
    let mut piece = 0;
    for (event, range) in Parser::new_ext(&text[body..], options()).into_offset_iter() {
        let range = range.start + body..range.end + body;
        if range.start < from {
            continue;
        }
        if range.start >= until {
            break;
        }
        while blocks[block].range.end <= range.start {
            block += 1;
        }
        while ranges[piece].end <= block {
            piece += 1;
        }
        end_before(piece, &mut writing);
        let (writer, next) = writing.get_or_insert_with(|| begin(piece));
        for before in *next..block {
            writer.block = before;
            writer.block_without_events(before);
        }
        if block >= *next {
            *next = block + 1;
            // A top-level block starts with nothing open but the raw tags of its run.
            writer.depth = 0;
        }
        writer.block = block;
        writer.event(event, range);
    }
    end_before(ranges.len(), &mut writing);
    (pieces, spots)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::single_range_in_vec_init)]

    use super::*;
    use crate::document::parse;

    fn pieces(text: &str) -> Vec<Range<usize>> {
        pieces_of(text, &parse(text))
    }

    fn html(text: &str) -> Vec<String> {
        let parsed = parse(text);
        let all = 0..parsed.blocks.len();
        render(text, &parsed, &Settings::default(), all)
            .0
            .into_iter()
            .map(|piece| piece.html)
            .collect()
    }

    /// Protects "Runs of blocks that belong together": a run ends at the first later block of
    /// HTML at whose end every tag is closed, and a run inside a run is part of the outer one.
    #[test]
    fn a_run_ends_where_every_tag_is_closed() {
        assert_eq!(
            pieces("<div>\n\n<details>\n\nx\n\n</details>\n\n</div>\n\nafter\n"),
            [0..5, 5..6]
        );
        // A tag that is opened inside the run and never closed is closed with the run.
        assert_eq!(pieces("<details>\n\n<b>\n\n</details>\n"), vec![0..3]);
        assert_eq!(
            html("<details>\n\n<b>\n\ntext\n\n</details>\n"),
            ["<details><b><p>text</p></b></details>"]
        );
        // Two runs that follow each other, and a block of HTML that is whole by itself.
        assert_eq!(
            pieces("<div>\n\na\n\n</div>\n\n<p>whole</p>\n\n<div>\n\nb\n\n</div>\n"),
            [0..3, 3..4, 4..7]
        );
        // A closing tag that closes nothing does not end a run, and a tag that is shown as
        // text opens none.
        assert_eq!(pieces("<div>\n\n</p>\n\n</div>\n"), vec![0..3]);
        assert_eq!(pieces("<iframe>\n\nx\n\n</iframe>\n"), [0..1, 1..2, 2..3]);
        assert_eq!(
            pieces("<a href=\"javascript:x\">\n\nx\n\n</a>\n"),
            [0..1, 1..2, 2..3]
        );
    }

    /// Protects the limit of a run: 1,000 top-level blocks. One more, and there is no run: the
    /// tag is closed at the end of its own block.
    #[test]
    fn a_run_holds_at_most_the_limit() {
        let with =
            |paragraphs: usize| format!("<details>\n\n{}</details>\n", "p\n\n".repeat(paragraphs));
        assert_eq!(pieces(&with(RUN_LIMIT - 2)), vec![0..RUN_LIMIT]);
        let too_long = with(RUN_LIMIT - 1);
        assert_eq!(pieces(&too_long).len(), RUN_LIMIT + 1);
        let shown = html(&too_long);
        assert_eq!(shown[0], "<details></details>");
        assert_eq!(shown[RUN_LIMIT], "&lt;/details&gt;");
    }

    /// Protects T9 and the limit on looking for runs: the blocks looked at in vain are counted,
    /// and once the count is used up no further run is looked for. A document built of tags
    /// nobody closes therefore costs what its size allows, and no more.
    #[test]
    fn looking_for_runs_that_have_no_end_is_held_to_its_count() {
        let with = |unclosed: usize| {
            format!(
                "{}{}<details>\n\nx\n\n</details>\n",
                "<div>\n\n".repeat(unclosed),
                "p\n\n".repeat(1200)
            )
        };
        // 500 tags nobody closes cost 500,000 looks: the run at the end is still found.
        let found = pieces(&with(500));
        assert_eq!(found.last(), Some(&(1700..1703)));
        // 1,100 of them would cost 1,100,000, and the count for 2,303 blocks is 1,036,848.
        let given_up = pieces(&with(1100));
        assert_eq!(given_up.len(), 2303);
        assert_eq!(given_up.last(), Some(&(2302..2303)));
    }

    /// Protects the speed rule that only what is on screen is asked for: the pieces of some
    /// blocks are the pieces the whole document gives for them, and a block inside a run
    /// brings its whole run.
    #[test]
    fn some_blocks_give_the_pieces_of_the_whole() {
        let text = "---\ntitle: x\n---\n\n# One\n\n[a]: /x\n[a]: /y\n\n<details>\n\n- [ ] task [a]\n\n</details>\n\n## One\n\ntext[^1] <a id=\"s\"></a>\n\n[^1]: note\n\n[b]: /z\n";
        let parsed = parse(text);
        let count = parsed.blocks.len();
        let settings = Settings::default();
        let (whole, spots) = render(text, &parsed, &settings, 0..count);
        assert_eq!(
            whole
                .iter()
                .map(|piece| piece.blocks.clone())
                .collect::<Vec<_>>(),
            [0..1, 1..2, 2..3, 3..4, 4..7, 7..8, 8..9, 9..10, 10..11]
        );
        assert_eq!(
            spots,
            [Spot {
                name: "s".into(),
                block: 8
            }]
        );
        for from in 0..count {
            for to in from..=count {
                let expected: Vec<&Piece> = whole
                    .iter()
                    .filter(|piece| piece.blocks.start < to && from < piece.blocks.end)
                    .collect();
                let some = render(text, &parsed, &settings, from..to).0;
                assert_eq!(some.iter().collect::<Vec<_>>(), expected, "{from}..{to}");
            }
        }
    }

    /// Protects the agreement of the two readers of nesting: what the blocks call too deep is
    /// what is shown as source, for a block and for a rule, and a heading there has no name.
    #[test]
    fn what_is_too_deep_is_shown_as_the_blocks_say() {
        for inside in ["deep", "# deep", "---", "- deep", "```\ndeep\n```"] {
            let text = format!("{}{inside}\n", "> ".repeat(NESTING_LIMIT));
            let parsed = parse(&text);
            let shown = html(&text).concat();
            assert_eq!(shown.matches("nesting_too_deep").count(), 1, "{inside}");
            assert_eq!(
                shown.matches("<blockquote>").count(),
                NESTING_LIMIT,
                "{inside}"
            );
            assert!(parsed.headings.is_empty(), "{inside}");
            // Two levels less, which leaves room for a list and its item, and it is shown as
            // what it is.
            let text = format!("{}{inside}\n", "> ".repeat(NESTING_LIMIT - 2));
            assert!(!html(&text).concat().contains("data-source"), "{inside}");
        }
    }

    /// Protects the deliverable "the same block gives the same HTML each time".
    #[test]
    fn the_same_text_gives_the_same_html() {
        let text = "# A\n\n[x][b] [y][a]\n\n[a]: /1\n[b]: /2\n\n- [ ] t[^1]\n\n[^1]: n\n";
        assert_eq!(html(text), html(text));
    }

    /// Protects "Strikethrough" and "What is left alone" in the profile: one tilde on each side
    /// of a word strikes through, and inside a word tildes are the characters they are.
    #[test]
    fn one_tilde_strikes_through_a_word() {
        assert_eq!(
            html("~one~ and H~2~O\n"),
            ["<p><del>one</del> and H~2~O</p>"]
        );
    }
}
