//! The judge of the core's HTML: a reader of HTML that is not our own reads what the core
//! wrote, and everything in it is held to lists written here a second time, from the profile's
//! specification and not from the core's code (decision record 0005).

use std::cell::RefCell;

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, CommentToken, DoctypeToken, EOFToken, NullCharacterToken,
    ParseError, StartTag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};

/// The tags a document may put on the page, and after them the one more that the core writes
/// itself: the box of a task.
const TAGS: &str = "a abbr b bdo blockquote br caption cite code dd del details dfn div dl dt em \
    figcaption figure h1 h2 h3 h4 h5 h6 hr i img ins kbd li mark ol p pre q rp rt ruby s samp \
    small span strike strong sub summary sup table tbody td tfoot th thead time tr tt u ul var \
    wbr input";

/// The attributes that may be on the page: those a document may write, and those the core
/// marks its own HTML with.
const ATTRIBUTES: &str = "title lang dir align href alt width height colspan rowspan valign \
    start open datetime type disabled checked data-name data-callout data-language \
    data-diagram data-task data-task-at data-frontmatter data-footnote data-footnote-note \
    data-source data-wikilink data-local data-remote data-spot data-math data-html-comment";

/// What the judge found in a piece of HTML.
#[derive(Debug, Default)]
pub struct Judged {
    /// The text a reader sees.
    pub text: String,
    /// Everything that must not be there, in words.
    pub faults: Vec<String>,
    /// The opening tags, by name.
    pub tags: Vec<String>,
}

/// What kind of address a value is, found another way than the core finds it: as a browser
/// reads an address, which drops tabs and line endings and the spaces around it.
fn address_is_allowed(value: &str, kinds: &[&str]) -> bool {
    let read: String = value
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect();
    let read = read
        .trim_matches(|character: char| character <= ' ')
        .to_ascii_lowercase();
    let slashes = read
        .chars()
        .take_while(|character| matches!(character, '/' | '\\'))
        .count();
    if slashes >= 2 || read.chars().any(char::is_control) {
        return false;
    }
    match read.find([':', '/', '?', '#']) {
        Some(at) if read[at..].starts_with(':') => kinds.contains(&&read[..at]),
        _ => true,
    }
}

#[derive(Default)]
struct Sink {
    judged: RefCell<Judged>,
}

impl TokenSink for Sink {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let mut judged = self.judged.borrow_mut();
        match token {
            TagToken(tag) => {
                let name = tag.name.to_string();
                if !TAGS.split_whitespace().any(|allowed| allowed == name) {
                    judged.faults.push(format!("the tag {name}"));
                }
                if tag.had_duplicate_attributes {
                    judged.faults.push(format!("an attribute twice on {name}"));
                }
                if tag.kind != StartTag {
                    if !tag.attrs.is_empty() {
                        judged.faults.push(format!("attributes on </{name}>"));
                    }
                    return TokenSinkResult::Continue;
                }
                judged.tags.push(name.clone());
                for attribute in &tag.attrs {
                    let attribute_name = attribute.name.local.to_string();
                    let value = attribute.value.to_string();
                    let allowed = ATTRIBUTES
                        .split_whitespace()
                        .any(|allowed| allowed == attribute_name);
                    let fits = match (name.as_str(), attribute_name.as_str()) {
                        ("a", "href") => address_is_allowed(&value, &["http", "https", "mailto"]),
                        (_, "href") => false,
                        ("img", "data-remote") => {
                            address_is_allowed(&value, &["http", "https"]) && value.contains(':')
                        }
                        ("img", "data-local") => address_is_allowed(&value, &[]),
                        ("input", "type") => value == "checkbox",
                        ("input", other) => matches!(other, "disabled" | "checked"),
                        (_, "type" | "disabled" | "checked") => false,
                        _ => true,
                    };
                    if !allowed || !fits {
                        judged.faults.push(format!(
                            "the attribute {attribute_name}={value:?} on {name}"
                        ));
                    }
                }
                if name == "input"
                    && !tag
                        .attrs
                        .iter()
                        .any(|attribute| &*attribute.name.local == "disabled")
                {
                    judged.faults.push("a box that can be clicked".into());
                }
            }
            CommentToken(_) => judged.faults.push("a comment".into()),
            DoctypeToken(_) => judged.faults.push("a doctype".into()),
            NullCharacterToken => judged.faults.push("a NUL".into()),
            // A name that stands for no character, as in `&bogus;`, is kept as it is written:
            // the core holds no list of the two thousand names HTML knows, and a browser shows
            // such a name as its characters, which is what escaping it would show too.
            ParseError(error) if error == "Invalid character reference" => {}
            ParseError(error) => judged.faults.push(format!("not well formed: {error}")),
            CharacterTokens(text) => judged.text.push_str(&text),
            EOFToken => {}
        }
        TokenSinkResult::Continue
    }
}

/// Reads a piece of HTML as a browser's reader of tags would and says what is in it.
pub fn judge(html: &str) -> Judged {
    let tokenizer = Tokenizer::new(Sink::default(), TokenizerOpts::default());
    let queue = BufferQueue::default();
    queue.push_back(StrTendril::from(html));
    let _ = tokenizer.feed(&queue);
    tokenizer.end();
    tokenizer.sink.judged.take()
}

/// Fails when the HTML holds anything that is not on the lists.
pub fn hold(html: &str, of: &str) {
    let judged = judge(html);
    assert!(
        judged.faults.is_empty(),
        "{:?}\nin the HTML {html:?}\nof {of:?}",
        judged.faults
    );
}
