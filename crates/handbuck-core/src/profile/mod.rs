//! The Markdown profile, and a block as safe HTML. Specified in
//! `docs/spec/markdown-profile.md`. All of it is pure: no file, no window, no clock.

pub mod addresses;
pub mod names;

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
