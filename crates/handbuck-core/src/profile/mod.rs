//! The Markdown profile, and a block as safe HTML. Specified in
//! `docs/spec/markdown-profile.md`. All of it is pure: no file, no window, no clock.

use std::ops::Range;

use serde::Serialize;

use crate::document::{Document, Parsed, parse};

pub mod addresses;
pub mod names;
mod render;

/// The most top-level blocks a run may hold. A starting value.
pub const RUN_LIMIT: usize = 1000;

/// How the title of an image is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImageTitle {
    /// When the image is pointed at.
    #[default]
    Tooltip,
    /// Under an image that stands alone in its paragraph; for any other, as a tooltip.
    Caption,
}

/// The settings of a person that change what is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Settings {
    pub image_title: ImageTitle,
}

/// One piece of HTML: a top-level block, or a run of them that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The top-level blocks it shows, by their place in the list.
    pub blocks: Range<usize>,
    pub html: String,
}

/// A spot to link to, made with `<a id="…"></a>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub name: String,
    /// The top-level block it stands in, by its place in the list.
    pub block: usize,
}

/// A heading in the outline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineHeading {
    pub level: u8,
    pub text: String,
    pub name: String,
    /// The top-level block it stands in, by its place in the list.
    pub block: usize,
}

/// The outline of a document: its headings and its spots, each in the order of the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outline {
    pub headings: Vec<OutlineHeading>,
    pub spots: Vec<Spot>,
}

/// The pieces of a document: each is one top-level block, or a run of them that belong
/// together. They cover every top-level block, in order.
pub fn pieces(text: &str, parsed: &Parsed) -> Vec<Range<usize>> {
    render::pieces_of(text, parsed)
}

/// The pieces of a document that hold one of the top-level blocks `wanted`, as HTML. `parsed`
/// is what parsing `text` gave. The same text and settings give the same HTML each time.
pub fn render(
    text: &str,
    parsed: &Parsed,
    settings: &Settings,
    wanted: Range<usize>,
) -> Vec<Piece> {
    render::render(text, parsed, settings, wanted).0
}

/// The outline of a document. `parsed` is what parsing `text` gave.
pub fn outline(text: &str, parsed: &Parsed) -> Outline {
    let block_at = |at: usize| parsed.blocks.partition_point(|block| block.range.end <= at);
    let headings = parsed
        .headings
        .iter()
        .map(|heading| OutlineHeading {
            level: heading.level,
            text: heading.text.clone(),
            name: heading.name.clone(),
            block: block_at(heading.at),
        })
        .collect();
    let all = 0..parsed.blocks.len();
    let spots = render::render(text, parsed, &Settings::default(), all).1;
    Outline { headings, spots }
}

/// Runs the input of a conformance case of the kind `render`, `render_captions` or `outline`
/// and gives what must be compared with its expected bytes. See `docs/spec/conformance.md`.
pub fn run_case(kind: &str, input: &[u8]) -> Vec<u8> {
    let document = match Document::from_bytes(input.to_vec()) {
        Ok(document) => document,
        Err(error) => return format!("refused document {}", error.code()).into_bytes(),
    };
    let text = document.text();
    let parsed = parse(text);
    if kind == "outline" {
        return serde_json::to_vec(&outline(text, &parsed)).unwrap_or_default();
    }
    let settings = Settings {
        image_title: if kind == "render_captions" {
            ImageTitle::Caption
        } else {
            ImageTitle::Tooltip
        },
    };
    let mut out = String::new();
    for piece in render(text, &parsed, &settings, 0..parsed.blocks.len()) {
        out.push_str(&piece.html);
        out.push('\n');
    }
    out.into_bytes()
}

mod escape;
mod html;

/// A piece of raw HTML as it is shown: through the allowed list, with every tag that it opens
/// closed. `block` says that it stands as a block of its own and not inside a line of text.
pub fn raw_html(html: &str, block: bool) -> String {
    let mut out = String::new();
    let mut open = html::Open::default();
    html::write(&mut out, html, block, &mut open, &mut Vec::new());
    html::close_all(&mut out, &mut open);
    out
}
mod frontmatter;
