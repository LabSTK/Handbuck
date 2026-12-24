//! The messages of the `Bridge`: what the interface asks of the core, and what the core answers.
//!
//! These types are written once, here. The TypeScript types in `ui/src/bridge/messages.ts` are
//! generated from them by `cargo xtask generate-types`, and `cargo xtask check` fails when the
//! two are out of step. The format is specified in `docs/spec/bridge.md`.

use serde::{Deserialize, Serialize};

/// A request from the interface to the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Asks which version of Handbuck the core is. It is written with braces because only then
    /// does a field the core does not know make the request a bad one.
    About {},
}

/// The core's answer to a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    /// The answer to [`Request::About`].
    About { version: String },
    /// The request could not be answered.
    Error { code: ErrorCode },
}

/// Why a request could not be answered. A code is not a message for a person: the interface
/// turns it into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The request was not valid JSON, or not a request the core knows.
    BadRequest,
}

/// Answers one request.
pub fn handle(request: Request) -> Response {
    match request {
        Request::About {} => Response::About {
            version: crate::version().to_string(),
        },
    }
}

/// Answers one request given as JSON, with the response as JSON. Every `Bridge` that reaches a
/// real core goes through this function, so the desktop app and the browser version cannot
/// differ in how a message is read or written.
pub fn handle_json(request: &str) -> String {
    let response = match serde_json::from_str::<Request>(request) {
        Ok(request) => handle(request),
        Err(_) => Response::Error {
            code: ErrorCode::BadRequest,
        },
    };
    // A response holds only strings and codes, so writing it as JSON cannot fail. Should it
    // ever, the answer is still a response and never a panic.
    serde_json::to_string(&response)
        .unwrap_or_else(|_| String::from(r#"{"type":"error","code":"bad_request"}"#))
}

/// The TypeScript form of the message types, for `ui/src/bridge/messages.ts`.
#[cfg(feature = "typescript")]
pub fn typescript() -> String {
    use ts_rs::{Config, TS};
    let config = Config::new();
    let declarations = [
        Request::decl(&config),
        Response::decl(&config),
        ErrorCode::decl(&config),
    ];
    let mut text = String::from(
        "// Generated from crates/handbuck-core/src/bridge.rs by `cargo xtask generate-types`.\n\
         // Do not edit: `cargo xtask check` fails when this file and the Rust types differ.\n",
    );
    for declaration in declarations {
        text.push_str("\nexport ");
        text.push_str(declaration.trim());
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Protects the acceptance of P00: "about" returns the core's version.
    #[test]
    fn about_returns_the_version_of_the_core() {
        assert_eq!(
            handle(Request::About {}),
            Response::About {
                version: crate::version().to_string()
            }
        );
    }

    /// Protects the format of the messages (`docs/spec/bridge.md`): the exact JSON of "about".
    #[test]
    fn about_as_json() {
        assert_eq!(
            handle_json(r#"{"type":"about"}"#),
            format!(r#"{{"type":"about","version":"{}"}}"#, crate::version())
        );
    }

    /// Protects error code `bad_request`: a request the core does not know is answered with the
    /// code, and the core does not panic.
    #[test]
    fn an_unknown_request_is_a_bad_request() {
        let expected = r#"{"type":"error","code":"bad_request"}"#;
        assert_eq!(handle_json(r#"{"type":"no_such_request"}"#), expected);
        assert_eq!(handle_json(r#"{"type":"about","extra":1}"#), expected);
        assert_eq!(handle_json("not json"), expected);
        assert_eq!(handle_json(""), expected);
    }
}
