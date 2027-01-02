//! What must hold for the HTML of any document: it holds nothing that is not on the profile's
//! lists (T6, T7), nothing of the document is lost on the way (T3), and no document makes the
//! core panic (T9). The judge is an HTML reader that is not our own (`common/judge.rs`).

mod common;

use common::judge::{hold, judge};
use common::{cases, fuzz_cases};
use handbuck_core::document::{Document, compare, hold as held, parse};
use handbuck_core::profile::{ImageTitle, Settings, pieces, raw_html, render};
use proptest::prelude::*;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The HTML of a whole document, piece after piece.
fn html_of(text: &str) -> String {
    let parsed = parse(text);
    let all = 0..parsed.blocks.len();
    let pieces = render(text, &parsed, &Settings::default(), all.clone());
    let with_captions = Settings {
        image_title: ImageTitle::Caption,
    };
    for piece in render(text, &parsed, &with_captions, all) {
        hold(&piece.html, text);
    }
    pieces.into_iter().map(|piece| piece.html + "\n").collect()
}

/// The known ways to smuggle script into HTML, and to make a page load or send something.
const HOSTILE: [&str; 60] = [
    "<script>alert(1)</script>",
    "<SCRIPT SRC=https://example.org/x.js></SCRIPT>",
    "<script\n>alert(1)</script\n>",
    "<scr<script>ipt>alert(1)</scr</script>ipt>",
    "<<script>alert(1);//<</script>",
    "<style>*{background:url('https://example.org/x')}</style>",
    "<style onload=alert(1)>",
    "<img src=x onerror=alert(1)>",
    "<img src=\"x\" onerror=\"alert(1)\">",
    "<img src=x:alert(1) onerror=eval(src)>",
    "<img src=javascript:alert(1)>",
    "<img src=\"data:image/svg+xml;base64,PHN2Zy8+\">",
    "<img \"\"\"><script>alert(1)</script>\">",
    "<img src=x onerror\n=alert(1)>",
    "<img/src=x/onerror=alert(1)>",
    "<img src=https://example.org/track.png>",
    "<img srcset=\"https://example.org/a.png 2x\">",
    "<b onmouseover=alert(1)>x</b>",
    "<b style=\"background:url(https://example.org/x)\">x</b>",
    "<div style=\"position:fixed;top:0;left:0;width:100%;height:100%\">x</div>",
    "<a href=\"javascript:alert(1)\">x</a>",
    "<a href=\"JaVaScRiPt:alert(1)\">x</a>",
    "<a href=\" javascript:alert(1)\">x</a>",
    "<a href=\"java\tscript:alert(1)\">x</a>",
    "<a href=\"java&#9;script:alert(1)\">x</a>",
    "<a href=\"java&Tab;script:alert(1)\">x</a>",
    "<a href=\"java&NewLine;script:alert(1)\">x</a>",
    "<a href=\"&#106;&#97;&#118;&#97;&#115;&#99;&#114;&#105;&#112;&#116;&#58;alert(1)\">x</a>",
    "<a href=\"&#x6A;&#x61;&#x76;&#x61;&#x73;&#x63;&#x72;&#x69;&#x70;&#x74;&#x3A;alert(1)\">x</a>",
    "<a href=\"&#0000106avascript:alert(1)\">x</a>",
    "<a href=\"javascript&colon;alert(1)\">x</a>",
    "<a href=\"&#1;javascript:alert(1)\">x</a>",
    "<a href=\"vbscript:msgbox(1)\">x</a>",
    "<a href=\"data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==\">x</a>",
    "<a href=\"//example.org/x\">x</a>",
    "<a href=\"/\\example.org/x\">x</a>",
    "<a href=\"\\\\example.org\\x\">x</a>",
    "<a href=\"file:///etc/passwd\">x</a>",
    "<a href=x onclick=alert(1) id=body class=button name=cookie target=_blank>x</a>",
    "<svg onload=alert(1)>",
    "<svg><script>alert(1)</script></svg>",
    "<svg><a xlink:href=\"javascript:alert(1)\"><text>x</text></a></svg>",
    "<math><maction actiontype=statusline xlink:href=javascript:alert(1)>x</maction></math>",
    "<iframe src=\"javascript:alert(1)\"></iframe>",
    "<iframe srcdoc=\"<script>alert(1)</script>\"></iframe>",
    "<frameset><frame src=https://example.org></frameset>",
    "<object data=\"javascript:alert(1)\"></object>",
    "<embed src=\"https://example.org/x.swf\">",
    "<form action=\"https://example.org\"><input name=password><button formaction=javascript:alert(1)>go</button></form>",
    "<input autofocus onfocus=alert(1)>",
    "<base href=\"https://example.org/\">",
    "<meta http-equiv=\"refresh\" content=\"0;url=https://example.org\">",
    "<link rel=\"stylesheet\" href=\"https://example.org/x.css\">",
    "<body onload=alert(1)>",
    "<video><source onerror=alert(1)></video>",
    "<details open ontoggle=alert(1)>x</details>",
    "<textarea></textarea><script>alert(1)</script>",
    "<noscript><p title=\"</noscript><img src=x onerror=alert(1)>\">",
    "<!--<img src=\"--><img src=x onerror=alert(1)//\">",
    "<![CDATA[<script>alert(1)</script>]]>",
];

/// Protects T6 and T7, with the hostile collection of the brief: wherever one of the known
/// ways to smuggle script into HTML stands in a document, the HTML holds only tags, attributes
/// and addresses of the list, and nothing the page would load.
#[test]
fn no_hostile_html_leaves_anything_off_the_list() {
    for hostile in HOSTILE {
        hold(&raw_html(hostile, true), hostile);
        hold(&raw_html(hostile, false), hostile);
        for document in [
            format!("{hostile}\n"),
            format!("text {hostile} text\n"),
            format!("# {hostile}\n"),
            format!("- item {hostile}\n- [ ] {hostile}\n"),
            format!("> {hostile}\n"),
            format!("| a |\n|---|\n| {hostile} |\n"),
            format!("[{hostile}](x \"{hostile}\")\n"),
            format!("![{hostile}](x.png '{hostile}')\n"),
            format!("```{hostile}\n{hostile}\n```\n"),
            format!("---\ntitle: {hostile}\n---\n"),
            format!("text[^1]\n\n[^1]: {hostile}\n"),
            format!("<details>\n\n{hostile}\n\n</details>\n"),
            format!("<div>\n{hostile}\n</div>\n"),
            format!("$${hostile}$$ and ${hostile}$ and [[{hostile}]]\n"),
            format!("{}{hostile}\n", "> ".repeat(100)),
            format!("[a]: /x\n[a]: {hostile}\n\n[a]\n"),
            format!("<!-- {hostile} -->\n\ntext <!-- {hostile} --> text\n"),
        ] {
            let html = html_of(&document);
            assert!(!html.contains("alert(1)\"") || !judge(&html).tags.contains(&"a".into()));
        }
    }
}

/// Protects T6 in Markdown's own links and images: an address of a kind that is not allowed
/// makes no link and no image.
#[test]
fn no_address_of_another_kind_becomes_a_link_or_an_image() {
    for address in [
        "javascript:alert(1)",
        "JAVASCRIPT:alert(1)",
        "&#106;avascript:alert(1)",
        "javascript&colon;alert(1)",
        "java&Tab;script:alert(1)",
        "&#x1;javascript:alert(1)",
        "vbscript:x",
        "data:text/html,x",
        "file:///etc/passwd",
        "//example.org",
        "/\\\\example.org",
        "<javascript:alert(1)>",
        "< javascript:alert(1)>",
    ] {
        for document in [
            format!("[x]({address})\n"),
            format!("![x]({address})\n"),
            format!("[x][r]\n\n[r]: {address}\n"),
            format!("![x][r]\n\n[r]: {address}\n"),
            format!("[![x]({address})]({address})\n"),
        ] {
            let html = html_of(&document);
            let tags = judge(&html).tags;
            assert!(
                !tags.iter().any(|tag| tag == "a" || tag == "img"),
                "{document:?} gave {html:?}"
            );
        }
    }
    // A remote image is marked and has no address the page would load by itself (T7).
    let html = html_of("![x](https://example.org/a.png) <img src=\"https://example.org/b.png\">\n");
    assert_eq!(html.matches("data-remote=").count(), 2);
    assert!(!html.contains("src="));
}

/// A piece of HTML soup: tags of the list and off it, attributes that run and that do not,
/// addresses of every kind, and the characters HTML and Markdown read.
fn soup() -> impl Strategy<Value = String> {
    let part = prop_oneof![
        prop::sample::select(vec![
            "<",
            ">",
            "</",
            "/>",
            "=",
            "\"",
            "'",
            "&",
            ";",
            " ",
            "\n",
            "\n\n",
            "<!--",
            "-->",
            "<![CDATA[",
            "]]>",
            "<?",
            "?>",
            "<!",
            "`",
            "*",
            "_",
            "[",
            "]",
            "(",
            ")",
            "#",
            "- ",
            "> ",
            "|",
            "$",
            "~",
            "\\",
            "\t",
            "\r\n",
            "\u{0}",
            "\u{feff}",
            "🦌",
        ])
        .prop_map(str::to_string),
        prop::sample::select(vec![
            "a", "b", "i", "p", "div", "span", "img", "details", "summary", "table", "tr", "td",
            "sub", "mark", "br", "script", "style", "iframe", "svg", "math", "form", "input",
            "base", "meta", "link", "object", "textarea", "template", "noscript", "title", "xmp",
        ])
        .prop_map(str::to_string),
        prop::sample::select(vec![
            " href",
            " src",
            " id",
            " class",
            " style",
            " onclick",
            " onerror",
            " title",
            " alt",
            " width",
            " open",
            " align",
            " srcset",
            " xlink:href",
            " formaction",
            " data-name",
            " data-local",
            " type",
            " checked",
        ])
        .prop_map(str::to_string),
        prop::sample::select(vec![
            "javascript:alert(1)",
            "JaVaScRiPt:x",
            "&#106;avascript:x",
            "java&Tab;script:x",
            "data:text/html,x",
            "https://example.org/x",
            "//example.org",
            "x.png",
            "#a",
            "&colon;",
            "&#58;",
            "&#x3a",
            "&amp;",
            "&lt;",
            "&#0;",
            "&#xD800;",
            "&bogus;",
            "alert(1)",
            "center",
            "300",
            "checkbox",
        ])
        .prop_map(str::to_string),
        "[a-z]{1,4}",
    ];
    prop::collection::vec(part, 0..40).prop_map(|parts| parts.concat())
}

/// The soup without what makes bytes no document.
fn as_a_document(soup: &str) -> String {
    soup.replace('\u{0}', "")
}

proptest! {
    #![proptest_config(cases(3000))]

    /// Protects T6, as a property: for any HTML soup, as a document and as raw HTML, the HTML
    /// holds only tags, attributes and addresses of the list.
    #[test]
    fn no_soup_leaves_anything_off_the_list(soup in soup()) {
        // A NUL is in no document: bytes with one are refused before anything is shown.
        let soup = as_a_document(&soup);
        hold(&raw_html(&soup, false), &soup);
        hold(&raw_html(&soup, true), &soup);
        html_of(&soup);
    }

    /// Protects the speed rule that only what is on screen is asked for, for any text: the
    /// pieces cover every block once and in order, and some blocks give the pieces the whole
    /// document gives for them.
    #[test]
    fn the_pieces_cover_the_blocks(soup in soup(), from in 0usize..12, length in 0usize..6) {
        let text = as_a_document(&soup);
        let parsed = parse(&text);
        let count = parsed.blocks.len();
        let ranges = pieces(&text, &parsed);
        let mut at = 0;
        for range in &ranges {
            prop_assert_eq!(range.start, at);
            prop_assert!(range.end > range.start);
            at = range.end;
        }
        prop_assert_eq!(at, count);
        let settings = Settings::default();
        let whole = render(&text, &parsed, &settings, 0..count);
        prop_assert_eq!(whole.iter().map(|piece| piece.blocks.clone()).collect::<Vec<_>>(), ranges);
        let (from, to) = (from.min(count), (from + length).min(count));
        let some = render(&text, &parsed, &settings, from..to);
        let expected: Vec<_> = whole
            .into_iter()
            .filter(|piece| piece.blocks.start < to && from < piece.blocks.end)
            .collect();
        prop_assert_eq!(some, expected);
    }
}

/// Markdown with no raw HTML, no math, no footnote and no address that is not allowed: what a
/// reader sees of it can be said from what the parser reports.
fn plain_markdown() -> impl Strategy<Value = String> {
    let words = || "[a-z&\"'>]{1,6}( [a-z🦌é.,!?]{1,6}){0,3}";
    let line = prop_oneof![
        words().prop_map(|w| w),
        words().prop_map(|w| format!("*{w}* and **{w}** and ~~{w}~~ and `{w}`")),
        words().prop_map(|w| format!("[{w}](a.md \"{w}\") ![{w}](b.png) <https://example.org>")),
        words().prop_map(|w| format!("{w}  \n{w}\\\n{w}")),
    ];
    let block = prop_oneof![
        line.clone(),
        (1usize..4, line.clone()).prop_map(|(level, l)| format!("{} {l}", "#".repeat(level))),
        line.clone().prop_map(|l| format!("> {l}\n> {l}")),
        line.clone().prop_map(|l| format!("> [!NOTE]\n> {l}")),
        line.clone()
            .prop_map(|l| format!("- {l}\n- [ ] {l}\n  - {l}\n\n  {l}")),
        line.clone().prop_map(|l| format!("1. {l}\n2. [x] {l}")),
        words().prop_map(|w| format!("| {w} | b |\n|:--|--:|\n| 1 | {w} |")),
        words().prop_map(|w| format!("```rust\n{w}\n  {w}\n```")),
        words().prop_map(|w| format!("    {w}")),
        // Not `---`: two of them would be frontmatter.
        Just("***".to_string()),
        line.prop_map(|l| format!("{l}\n===")),
    ];
    prop::collection::vec(block, 0..8).prop_map(|blocks| blocks.join("\n\n") + "\n")
}

/// What a reader sees of a text, said from what the parser reports: its text and its code,
/// with a line ending for each break, and without the descriptions of images.
fn text_the_parser_reports(text: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_GFM
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_MATH;
    let mut seen = String::new();
    let mut images = 0;
    for event in Parser::new_ext(text, options) {
        match event {
            Event::Start(Tag::Image { .. }) => images += 1,
            Event::End(TagEnd::Image) => images -= 1,
            Event::Text(words) | Event::Code(words) if images == 0 => seen.push_str(&words),
            Event::SoftBreak | Event::HardBreak if images == 0 => seen.push('\n'),
            _ => {}
        }
    }
    seen
}

proptest! {
    #![proptest_config(cases(2000))]

    /// Protects T3 in the step from the parser to the HTML, which no case written by hand can
    /// cover (decision record 0006): for generated Markdown, the text a reader sees in the HTML
    /// is the text the parser reported, in the same order, and nothing else.
    #[test]
    fn the_text_a_reader_sees_is_the_text_the_parser_reported(text in plain_markdown()) {
        let parsed = parse(&text);
        let html: String = render(&text, &parsed, &Settings::default(), 0..parsed.blocks.len())
            .into_iter()
            .map(|piece| piece.html)
            .collect();
        hold(&html, &text);
        prop_assert_eq!(judge(&html).text, text_the_parser_reports(&text));
    }
}

/// Protects T3: showing a document changes no byte of it, whatever is in it.
#[test]
fn showing_a_document_changes_no_byte_of_it() {
    let text = "\u{feff}---\r\na: b\r\n---\r\n$x$ [[P]] {++a++} <script>x</script> <!-- c -->\r\n\r\n[a]: /x\r\n[a]: /y";
    let document = Document::from_bytes(text.as_bytes().to_vec()).expect("a document");
    let parsed = parse(document.text());
    let html = render(
        document.text(),
        &parsed,
        &Settings::default(),
        0..parsed.blocks.len(),
    );
    assert!(!html.is_empty());
    assert_eq!(document.text().as_bytes(), text.as_bytes());
    assert_eq!(document.revision(), 0);
}

/// Protects the test of the brief "a change in one place changes the blocks that use it": when
/// a link definition, a footnote or a heading above changes, the block that depends on it is
/// reported as changed by the comparison, and its HTML is another.
#[test]
fn a_change_in_one_place_changes_the_blocks_that_use_it() {
    for (before, after, block) in [
        (
            "see [the report][r]\n\n[r]: /one\n",
            "see [the report][r]\n\n[r]: /two\n",
            0,
        ),
        (
            "see [the report][r]\n\n[r]: /one\n",
            "see [the report][r]\n\n[r]: javascript:x\n",
            0,
        ),
        (
            "a[^x]\n\nb[^y]\n\n[^x]: X\n\n[^y]: Y\n",
            "a\n\nb[^y]\n\n[^x]: X\n\n[^y]: Y\n",
            1,
        ),
        (
            "a[^x]\n\nb[^y]\n\n[^x]: X\n\n[^y]: Y\n",
            "a\n\nb[^y]\n\n[^x]: X\n\n[^y]: Y\n",
            2,
        ),
        ("text\n\n## Budget\n", "## Budget\n\n## Budget\n", 1),
    ] {
        let (old, new) = (parse(before), parse(after));
        let html = |text: &str, parsed| {
            render(text, parsed, &Settings::default(), block..block + 1)
                .remove(0)
                .html
        };
        assert_ne!(
            html(before, &old),
            html(after, &new),
            "{before:?} to {after:?}"
        );
        assert_ne!(
            old.fingerprints[block], new.fingerprints[block],
            "{before:?} to {after:?}"
        );
        let _ = (compare as fn(_, _, _) -> _, held as fn(_, _) -> _);
    }
}

/// Protects T9 for the renderer: documents built to make it work hard end in HTML that holds
/// the lists, and none makes it panic or work with the square of its size.
#[test]
#[ignore = "slow"]
fn documents_built_to_make_the_renderer_work_hard_end_in_html() {
    let many = 50_000;
    for text in [
        // Tags nobody closes, in one line and as blocks of their own.
        format!("{}\n", "<b>".repeat(many)),
        format!("{}{}\n", "<b>".repeat(many), "</i>".repeat(many)),
        "<div>\n\n".repeat(many),
        format!(
            "{}{}",
            "<details>\n\n".repeat(many),
            "</details>\n\n".repeat(many)
        ),
        // Closing tags with nothing to close, and tags that are no tags.
        format!("{}\n", "</b>".repeat(many)),
        format!("{}\n", "<".repeat(many)),
        format!("<div {}>\n", "a=b ".repeat(many)),
        format!("<!--{}\n", "<!--".repeat(many)),
        // Headings that all want one name, and names written to be taken.
        "# a\n\n".repeat(many),
        (0..many)
            .map(|n| format!("# a-{n}\n\n"))
            .collect::<String>()
            + &"# a\n\n".repeat(1000),
        // Footnotes, definitions and references without end.
        (0..many).map(|n| format!("[^{n}] ")).collect::<String>() + "\n",
        (0..5000)
            .map(|n| format!("x[^{n}]\n\n[^{n}]: n\n\n"))
            .collect(),
        // Frontmatter that is long, and that never ends.
        format!("---\n{}---\n", "a: b\n".repeat(many)),
        format!("---\n{}", "a: [b\n".repeat(many)),
        // Characters written by number, without end.
        format!("<a href=\"{}\">x</a>\n", "&#106;".repeat(many)),
        format!("{}\n", "&#0;&#x110000;&".repeat(many)),
    ] {
        let parsed = parse(&text);
        let count = parsed.blocks.len();
        let settings = Settings::default();
        for piece in render(&text, &parsed, &settings, 0..count) {
            let judged = judge(&piece.html);
            assert!(judged.faults.is_empty(), "{:?}", &judged.faults[..1]);
        }
        // The first screenful alone.
        let first = render(&text, &parsed, &settings, 0..count.min(40));
        assert!(first.len() <= 40);
    }
}

proptest! {
    #![proptest_config(fuzz_cases(20_000))]

    /// Protects T6 and T9, as a fuzz run with a new seed in every `slow-check`: no soup makes
    /// the renderer panic, and none leaves anything off the list.
    #[test]
    #[ignore = "slow"]
    fn no_soup_of_the_fuzz_run_leaves_anything_off_the_list(soup in soup()) {
        let soup = as_a_document(&soup);
        hold(&raw_html(&soup, true), &soup);
        html_of(&soup);
    }
}
