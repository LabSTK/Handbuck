//! Raw HTML from a document, shown through the allowed list. See "Raw HTML" in
//! `docs/spec/markdown-profile.md`.
//!
//! Nothing of a document is copied into the HTML as it stands. A tag is read into its name and
//! its attributes, each is looked up in the list, and a new tag is written from what was found,
//! with every value escaped. Everything else is written as escaped text. A mistake in reading a
//! tag can therefore show something oddly, and cannot put a tag on the page that is not on the
//! list.

use std::collections::BTreeMap;

use super::addresses::{self, Kind, Use};
use super::escape;

/// The tags that are shown as what they mean, in the order of the alphabet.
pub(crate) const ALLOWED: [&str; 61] = [
    "a",
    "abbr",
    "b",
    "bdo",
    "blockquote",
    "br",
    "caption",
    "cite",
    "code",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "mark",
    "ol",
    "p",
    "pre",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "tt",
    "u",
    "ul",
    "var",
    "wbr",
];
/// The allowed tags that hold nothing and are never closed.
const VOID: [&str; 4] = ["br", "hr", "img", "wbr"];

/// The raw tags that are open, innermost last.
#[derive(Debug, Default)]
pub(crate) struct Open {
    pub tags: Vec<&'static str>,
    /// How many of each name are open, so that a closing tag with nothing to close is known
    /// without a search: ten thousand of them cost ten thousand steps, whatever is open.
    each: BTreeMap<&'static str, usize>,
}

impl Open {
    fn push(&mut self, name: &'static str) {
        self.tags.push(name);
        *self.each.entry(name).or_insert(0) += 1;
    }

    /// Closes the innermost open tag of a name and every tag opened inside it, and gives them
    /// innermost first. Empty when no tag of that name is open.
    fn close(&mut self, name: &'static str) -> Vec<&'static str> {
        if self.each.get(name).copied().unwrap_or(0) == 0 {
            return Vec::new();
        }
        let at = self
            .tags
            .iter()
            .rposition(|tag| *tag == name)
            .unwrap_or(self.tags.len());
        let closed: Vec<&'static str> = self.tags.drain(at..).rev().collect();
        for tag in &closed {
            if let Some(count) = self.each.get_mut(tag) {
                *count -= 1;
            }
        }
        closed
    }

    fn close_every(&mut self) -> Vec<&'static str> {
        self.each.clear();
        self.tags.drain(..).rev().collect()
    }
}

/// Writes raw HTML through the allowed list. `open` holds the raw tags that are open where this
/// HTML stands and is left with those that are open after it. `block` says that the HTML
/// stands as a block of its own and not inside a line of text. Every name of a spot to link
/// to that the HTML makes is added to `spots`.
pub(crate) fn write(
    out: &mut String,
    html: &str,
    block: bool,
    open: &mut Open,
    spots: &mut Vec<String>,
) {
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        escape::text_of_html(out, &rest[..at]);
        rest = &rest[at..];
        let (piece, length) = piece(rest);
        let source = &rest[..length];
        rest = &rest[length..];
        match piece {
            Piece::Comment(words) => {
                let name = if block { "div" } else { "span" };
                out.push_str(&format!("<{name} data-html-comment>"));
                escape::text(out, words.trim());
                out.push_str(&format!("</{name}>"));
            }
            Piece::Opening(name, attributes) => match opening(name, &attributes, spots) {
                Some(tag) => {
                    out.push_str(&tag);
                    if !VOID.contains(&name) {
                        open.push(name);
                    }
                }
                None => escape::text_of_html(out, source),
            },
            Piece::Closing(name) => {
                let closed = open.close(name);
                if closed.is_empty() {
                    escape::text_of_html(out, source);
                }
                for tag in closed {
                    out.push_str(&format!("</{tag}>"));
                }
            }
            Piece::Text => escape::text_of_html(out, source),
        }
    }
    escape::text_of_html(out, rest);
}

/// What a piece of raw HTML does to the tags that are open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    Opens(&'static str),
    Closes(&'static str),
}

/// What a piece of raw HTML opens and closes, in order, as [`write`] would.
pub(crate) fn effects(html: &str) -> Vec<Effect> {
    let mut effects = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let (piece, length) = piece(rest);
        rest = &rest[length..];
        match piece {
            Piece::Opening(name, attributes)
                if !VOID.contains(&name)
                    && opening(name, &attributes, &mut Vec::new()).is_some() =>
            {
                effects.push(Effect::Opens(name));
            }
            Piece::Closing(name) => effects.push(Effect::Closes(name)),
            _ => {}
        }
    }
    effects
}

/// Applies effects to the tags that are open, as [`write`] would.
pub(crate) fn apply(effects: &[Effect], open: &mut Open) {
    for effect in effects {
        match effect {
            Effect::Opens(name) => open.push(name),
            Effect::Closes(name) => {
                open.close(name);
            }
        }
    }
}

/// Closes every raw tag that is still open, innermost first.
pub(crate) fn close_all(out: &mut String, open: &mut Open) {
    for tag in open.close_every() {
        out.push_str(&format!("</{tag}>"));
    }
}

/// What stands at a `<`.
enum Piece<'a> {
    /// `<!-- … -->`, with the words between.
    Comment(&'a str),
    /// The opening tag of an allowed name, with its attributes as written: each name in small
    /// letters, each value without its quotes.
    Opening(&'static str, Vec<(String, &'a str)>),
    /// The closing tag of an allowed name.
    Closing(&'static str),
    /// Anything else. It is shown as the characters it is written with.
    Text,
}

/// The name on the allowed list that `name` is, in any mix of capitals.
fn allowed(name: &str) -> Option<&'static str> {
    let small = name.to_ascii_lowercase();
    ALLOWED
        .binary_search(&small.as_str())
        .ok()
        .map(|at| ALLOWED[at])
}

/// Reads what stands at the start of `html`, which starts with `<`, and says how many bytes
/// of it that is.
fn piece(html: &str) -> (Piece<'_>, usize) {
    let bytes = html.as_bytes();
    let until = |end: &str, from: usize| {
        html[from..]
            .find(end)
            .map_or(html.len(), |at| from + at + end.len())
    };
    if let Some(words) = html.strip_prefix("<!--") {
        return match words.find("-->") {
            Some(end) => (Piece::Comment(&words[..end]), 4 + end + 3),
            None => (Piece::Comment(words), html.len()),
        };
    }
    if html.starts_with("<![CDATA[") {
        return (Piece::Text, until("]]>", 0));
    }
    if html.starts_with("<?") {
        return (Piece::Text, until("?>", 0));
    }
    if html.starts_with("<!") {
        return (Piece::Text, until(">", 0));
    }
    let closing = bytes.get(1) == Some(&b'/');
    let start = if closing { 2 } else { 1 };
    let mut at = start;
    if !bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
        return (Piece::Text, 1);
    }
    while bytes
        .get(at)
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
    {
        at += 1;
    }
    let name = &html[start..at];
    let space = |at: &mut usize, also_slash: bool| {
        while bytes
            .get(*at)
            .is_some_and(|byte| byte.is_ascii_whitespace() || (also_slash && *byte == b'/'))
        {
            *at += 1;
        }
    };
    if closing {
        space(&mut at, false);
        if bytes.get(at) != Some(&b'>') {
            return (Piece::Text, 1);
        }
        return match allowed(name) {
            Some(name) => (Piece::Closing(name), at + 1),
            None => (Piece::Text, at + 1),
        };
    }
    let mut attributes: Vec<(String, &str)> = Vec::new();
    loop {
        let before = at;
        space(&mut at, true);
        match bytes.get(at) {
            Some(b'>') => break,
            None => return (Piece::Text, 1),
            // An attribute starts after a space or a slash.
            Some(_) if at == before => return (Piece::Text, 1),
            Some(_) => {}
        }
        let name_start = at;
        while bytes.get(at).is_some_and(|byte| {
            !byte.is_ascii_whitespace() && !matches!(byte, b'"' | b'\'' | b'<' | b'>' | b'/' | b'=')
        }) {
            at += 1;
        }
        if at == name_start {
            return (Piece::Text, 1);
        }
        let attribute = html[name_start..at].to_ascii_lowercase();
        let after_name = at;
        space(&mut at, false);
        if bytes.get(at) != Some(&b'=') {
            at = after_name;
            attributes.push((attribute, ""));
            continue;
        }
        at += 1;
        space(&mut at, false);
        let value = match bytes.get(at) {
            Some(quote @ (b'"' | b'\'')) => {
                let Some(length) = bytes[at + 1..].iter().position(|byte| byte == quote) else {
                    return (Piece::Text, 1);
                };
                let value = &html[at + 1..at + 1 + length];
                at += length + 2;
                value
            }
            _ => {
                let value_start = at;
                while bytes.get(at).is_some_and(|byte| {
                    !byte.is_ascii_whitespace()
                        && !matches!(byte, b'"' | b'\'' | b'<' | b'>' | b'=' | b'`')
                }) {
                    at += 1;
                }
                if at == value_start {
                    return (Piece::Text, 1);
                }
                &html[value_start..at]
            }
        };
        attributes.push((attribute, value));
    }
    match allowed(name) {
        Some(name) => (Piece::Opening(name, attributes), at + 1),
        None => (Piece::Text, at + 1),
    }
}

/// Whether a value is digits, and with `percent` digits and `%`.
fn is_a_number(value: &str, percent: bool) -> bool {
    let digits = if percent {
        value.strip_suffix('%').unwrap_or(value)
    } else {
        value
    };
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// The opening tag to write for an allowed name and the attributes found with it. `None` when
/// the tag has an address that is not allowed: it is then shown as text, whole.
fn opening(
    name: &'static str,
    attributes: &[(String, &str)],
    spots: &mut Vec<String>,
) -> Option<String> {
    let mut tag = format!("<{name}");
    let mut written: Vec<&str> = Vec::new();
    let mut spot = None;
    for (attribute, value) in attributes {
        let attribute = attribute.as_str();
        // The first of two attributes of one name is the one a browser reads.
        if written.contains(&attribute) {
            continue;
        }
        written.push(attribute);
        let small = value.trim().to_ascii_lowercase();
        let one_of = |values: &[&str]| values.contains(&small.as_str());
        // What is written for the attribute: its name on the page, and its value.
        let (as_name, as_value): (&str, Option<String>) = match (name, attribute) {
            (_, "title" | "lang") | ("img", "alt") | ("time", "datetime") => {
                let mut kept = String::new();
                escape::text_of_html(&mut kept, value);
                tag.push_str(&format!(" {attribute}=\"{kept}\""));
                continue;
            }
            (_, "dir") if one_of(&["ltr", "rtl", "auto"]) => (attribute, Some(small)),
            (_, "align") if one_of(&["left", "center", "right", "justify"]) => {
                (attribute, Some(small))
            }
            ("td" | "th", "valign") if one_of(&["top", "middle", "bottom", "baseline"]) => {
                (attribute, Some(small))
            }
            ("td" | "th", "colspan" | "rowspan") | ("ol", "start")
                if is_a_number(&small, false) =>
            {
                (attribute, Some(small))
            }
            ("img", "width" | "height") if is_a_number(&small, true) => (attribute, Some(small)),
            ("details", "open") => (attribute, None),
            ("a", "id") => {
                let name = escape::address_of_html(value);
                spot = Some(name.clone());
                ("data-spot", Some(name))
            }
            ("a", "href") => {
                let address = escape::address_of_html(value);
                let address = addresses::trimmed(&address);
                match addresses::kind(address, Use::Link) {
                    Kind::NotAllowed => return None,
                    Kind::Relative | Kind::Absolute => (attribute, Some(address.to_string())),
                }
            }
            ("img", "src") => {
                let address = escape::address_of_html(value);
                let address = addresses::trimmed(&address);
                match addresses::kind(address, Use::Image) {
                    Kind::NotAllowed => return None,
                    Kind::Relative => ("data-local", Some(address.to_string())),
                    Kind::Absolute => ("data-remote", Some(address.to_string())),
                }
            }
            _ => continue,
        };
        tag.push(' ');
        tag.push_str(as_name);
        if let Some(value) = as_value {
            tag.push_str("=\"");
            escape::text(&mut tag, &value);
            tag.push('"');
        }
    }
    tag.push('>');
    spots.extend(spot);
    Some(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown_with_spots(html: &str, block: bool) -> (String, Vec<String>) {
        let mut out = String::new();
        let mut open = Open::default();
        let mut spots = Vec::new();
        write(&mut out, html, block, &mut open, &mut spots);
        close_all(&mut out, &mut open);
        (out, spots)
    }

    fn shown(html: &str) -> String {
        shown_with_spots(html, false).0
    }

    /// Protects the list in the profile: it is the list the specification prints, in order.
    #[test]
    fn the_list_is_in_order_and_holds_nothing_that_runs_or_loads() {
        assert!(ALLOWED.is_sorted());
        for name in [
            "script",
            "style",
            "iframe",
            "frame",
            "object",
            "embed",
            "form",
            "input",
            "button",
            "base",
            "meta",
            "link",
            "svg",
            "math",
            "textarea",
            "select",
            "template",
            "noscript",
            "title",
            "xmp",
            "plaintext",
            "video",
            "audio",
            "source",
            "picture",
            "body",
            "html",
            "head",
            "font",
        ] {
            assert!(!ALLOWED.contains(&name), "{name}");
        }
        assert!(VOID.iter().all(|name| ALLOWED.contains(name)));
    }

    /// Protects the profile's rule: an allowed tag is written again from its name.
    #[test]
    fn an_allowed_tag_is_shown() {
        assert_eq!(shown("H<sub>2</sub>O"), "H<sub>2</sub>O");
        assert_eq!(shown("<MARK>m</Mark >"), "<mark>m</mark>");
        assert_eq!(shown("a<br>b<br/>c<hr />"), "a<br>b<br>c<hr>");
        assert_eq!(
            shown("<details open><summary>S</summary>x</details>"),
            "<details open><summary>S</summary>x</details>"
        );
        assert_eq!(shown("<b\n title=\"x\"\n>y</b>"), "<b title=\"x\">y</b>");
    }

    /// Protects T6 and T3: a tag that is not on the list is shown as the characters it is
    /// written with, and what is between such tags is text.
    #[test]
    fn a_tag_that_is_not_allowed_is_shown_as_text() {
        assert_eq!(
            shown("<script>alert(1)</script>"),
            "&lt;script&gt;alert(1)&lt;/script&gt;"
        );
        for tag in [
            "<SCRIPT SRC=//example.org/x.js>",
            "<style>*{background:url(https://example.org)}</style>",
            "<iframe src=\"https://example.org\">",
            "<svg onload=alert(1)>",
            "<math><mi xlink:href=\"javascript:alert(1)\">",
            "<form action=\"https://example.org\"><input name=q><button>go</button>",
            "<base href=\"https://example.org/\">",
            "<meta http-equiv=\"refresh\" content=\"0;url=https://example.org\">",
            "<link rel=stylesheet href=https://example.org/x.css>",
            "<object data=x>",
            "<embed src=x>",
            "<video src=x onerror=alert(1)>",
            "<textarea>",
            "<template>",
            "<picture><source srcset=\"https://example.org/a.png\">",
            "<font color=red>",
            "<x-custom onclick=alert(1)>",
            "<!DOCTYPE html>",
            "<?php echo 1 ?>",
            "<![CDATA[<script>alert(1)</script>]]>",
        ] {
            let html = shown(tag);
            assert!(!html.contains('<'), "{tag} gave {html}");
            let mut escaped = String::new();
            escape::text_of_html(&mut escaped, tag);
            assert_eq!(html, escaped, "{tag}");
        }
    }

    /// Protects T6: only the attributes of the list are written, each in the form the list
    /// gives, and never one that runs or styles.
    #[test]
    fn only_allowed_attributes_are_written() {
        assert_eq!(
            shown(
                "<div class=\"x\" style=\"color:red\" onclick=\"alert(1)\" id=\"z\" ALIGN=\"Center\" data-task=\"open\">t</div>"
            ),
            "<div align=\"center\">t</div>"
        );
        assert_eq!(
            shown("<b onmouseover=alert(1) title='He said \"hi\" <b> &amp; &copy;'>x</b>"),
            "<b title=\"He said &quot;hi&quot; &lt;b&gt; &amp; &copy;\">x</b>"
        );
        assert_eq!(
            shown("<td colspan=2 rowspan=\"x\" valign=TOP align=left>c</td>"),
            "<td colspan=\"2\" valign=\"top\" align=\"left\">c</td>"
        );
        assert_eq!(
            shown("<ol start=\"3\" type=\"a\"><li>x</li></ol>"),
            "<ol start=\"3\"><li>x</li></ol>"
        );
        assert_eq!(
            shown("<p dir=RTL lang=\"he\" align=\"wrong\">x</p>"),
            "<p dir=\"rtl\" lang=\"he\">x</p>"
        );
        assert_eq!(
            shown("<time datetime=\"2027-01-02\">today</time>"),
            "<time datetime=\"2027-01-02\">today</time>"
        );
        assert_eq!(shown("<b title=a title=b>x</b>"), "<b title=\"a\">x</b>");
        assert_eq!(shown("<b/onclick=alert(1)>x</b>"), "<b>x</b>");
        assert_eq!(
            shown("<details open=\"\">x</details>"),
            "<details open>x</details>"
        );
    }

    /// Protects T6 and T7: an image is written without an address the page would load by
    /// itself, and a link only with an address of an allowed kind.
    #[test]
    fn addresses_in_raw_html_are_checked() {
        assert_eq!(
            shown("<IMG SRC=\"a b.png\" WIDTH=50 height=\"20%\" onerror=alert(1) alt='a &amp; b'>"),
            "<img data-local=\"a b.png\" width=\"50\" height=\"20%\" alt=\"a &amp; b\">"
        );
        assert_eq!(
            shown("<img src=\"https://example.org/a.png\" width=\"50px\">"),
            "<img data-remote=\"https://example.org/a.png\">"
        );
        assert_eq!(shown("<img alt=\"none\">"), "<img alt=\"none\">");
        assert_eq!(
            shown("<a href=\"x?a=1&amp;b=2&c=3\" title=\"t\">l</a>"),
            "<a href=\"x?a=1&amp;b=2&amp;c=3\" title=\"t\">l</a>"
        );
        assert_eq!(
            shown("<a href=\" https://example.org \">l</a>"),
            "<a href=\"https://example.org\">l</a>"
        );
        for tag in [
            "<a href=\"javascript:alert(1)\">",
            "<a href=\"JaVaScRiPt:alert(1)\">",
            "<a href=\" javascript:alert(1)\">",
            "<a href=\"&#106;avascript:alert(1)\">",
            "<a href=\"&#x6A;avascript&colon;alert(1)\">",
            "<a href=\"&#106avascript:alert(1)\">",
            "<a href=\"java&Tab;script:alert(1)\">",
            "<a href='jav&#x0A;ascript:alert(1)'>",
            "<a href=\"java\tscript:alert(1)\">",
            "<a href=\"data:text/html,x\">",
            "<a href=\"//example.org\">",
            "<a href=javascript:alert(1)>",
            "<img src=\"javascript:alert(1)\">",
            "<img src=\"data:image/svg+xml,x\">",
            "<img src=\"mailto:a@example.org\">",
        ] {
            // The tag is shown as text, whole: nothing of it is dropped (T3).
            let mut as_text = String::new();
            escape::text_of_html(&mut as_text, tag);
            assert_eq!(shown(tag), as_text, "{tag}");
        }
        // The first of two attributes of one name is the one a browser reads.
        assert_eq!(
            shown("<img src=x src=\"javascript:alert(1)\">"),
            "<img data-local=\"x\">"
        );
    }

    /// Protects the profile's "A spot to link to": `id` on `a` makes one, and no `id` is
    /// written.
    #[test]
    fn an_id_on_a_makes_a_spot() {
        assert_eq!(
            shown_with_spots("<a id=\"spot &amp; more\"></a><a ID=two href=\"#x\">y</a><b id=no>", false),
            (
                "<a data-spot=\"spot &amp; more\"></a><a data-spot=\"two\" href=\"#x\">y</a><b></b>".to_string(),
                vec!["spot & more".to_string(), "two".to_string()]
            )
        );
    }

    /// Protects the profile's rule: what is shown is always whole. A tag that is not closed is
    /// closed, and a closing tag with nothing to close is text.
    #[test]
    fn what_is_opened_is_closed() {
        assert_eq!(shown("<b>x"), "<b>x</b>");
        assert_eq!(shown("<b><i>x</b>y"), "<b><i>x</i></b>y");
        assert_eq!(shown("x</b></script>"), "x&lt;/b&gt;&lt;/script&gt;");
        assert_eq!(shown("<b>x</i></b>"), "<b>x&lt;/i&gt;</b>");
        assert_eq!(shown("</br></img>"), "&lt;/br&gt;&lt;/img&gt;");
        // Across two pieces of one line of text, as the parser hands them over.
        let mut out = String::new();
        let mut open = Open::default();
        let mut spots = Vec::new();
        write(&mut out, "<sub>", false, &mut open, &mut spots);
        out.push('2');
        assert_eq!(open.tags, ["sub"]);
        write(&mut out, "</sub>", false, &mut open, &mut spots);
        assert_eq!((out.as_str(), open.tags.len()), ("<sub>2</sub>", 0));
    }

    /// Protects "HTML comments" in the profile: the words are handed over as text, marked.
    #[test]
    fn an_html_comment_is_a_note() {
        assert_eq!(
            shown("a <!-- a <b>note</b> --> b"),
            "a <span data-html-comment>a &lt;b&gt;note&lt;/b&gt;</span> b"
        );
        assert_eq!(
            shown_with_spots("<!--\nnote\n-->\n", true).0,
            "<div data-html-comment>note</div>\n"
        );
        assert_eq!(
            shown("<!---->x<!-- open"),
            "<span data-html-comment></span>x<span data-html-comment>open</span>"
        );
    }

    /// Protects T6: text that only looks like a tag is text.
    #[test]
    fn what_is_no_tag_is_text() {
        for (html, expected) in [
            ("a < b > c", "a &lt; b &gt; c"),
            ("<b", "&lt;b"),
            ("<b title=\"x", "&lt;b title=&quot;x"),
            ("<b <script>>", "&lt;b &lt;script&gt;&gt;"),
            ("< b>", "&lt; b&gt;"),
            ("<1>", "&lt;1&gt;"),
            ("</>", "&lt;/&gt;"),
            ("<b =x>", "&lt;b =x&gt;"),
            ("&copy; &bogus <", "&copy; &amp;bogus &lt;"),
        ] {
            assert_eq!(shown(html), expected, "{html}");
        }
    }
}
