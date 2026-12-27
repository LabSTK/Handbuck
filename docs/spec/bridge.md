# The `Bridge`

How the interface reaches the core. This is the truth about what is built; the Rust types in
`crates/handbuck-core/src/bridge.rs` are its source, and the TypeScript types in
`ui/src/bridge/messages.ts` are generated from them.

## The interface

```ts
interface Bridge {
  request(request: Request): Promise<Response>;
}
```

One request gets one response. The promise always resolves: a request the core cannot answer is
answered with a response of type `error`. Requests may be made at the same time; each gets its own
answer.

The core sends nothing by itself yet. Events from the core to the interface are added by the phase
that first needs them (live updates).

## The three implementations

| Name | Where it runs | How it reaches the core |
|---|---|---|
| `TauriBridge` | The desktop app | The Tauri command `bridge_request`, which takes the request as JSON text and returns the response as JSON text. The command runs off the thread that draws |
| `WorkerBridge` | A browser | A worker that holds the core as WebAssembly. It is sent `{ id, request }` with the request as JSON text and answers `{ id, response }` |
| `FakeBridge` | Tests of the interface | Answers as the core does, or with what a test scripted. Records what was asked |

Both real ones hand the core the request as text and get text back. The core alone reads and writes
the JSON, in `handbuck_core::bridge::handle_json`, so the desktop app and the browser version
cannot differ in how a message is read.

## Messages

A message is a JSON object with a `type`. Field names and types are in `snake_case`.

### Requests

| `type` | Fields | Answered with |
|---|---|---|
| `about` | none | `about` |

### Responses

| `type` | Fields | Meaning |
|---|---|---|
| `about` | `version`: text, as `major.minor.patch` | The version of Handbuck the core is |
| `error` | `code`: an error code | The request could not be answered |

### Error codes

| `code` | When |
|---|---|
| `bad_request` | The request is not JSON, has a `type` the core does not know, or has a field the core does not know |

A code is not a message for a person. The interface turns it into one from its catalogue of
messages.

## Strictness

A field the core does not know makes a request a `bad_request`; it is not ignored. An interface
and a core of different versions therefore fail loudly and at once, not subtly later.

## The contract

`ui/src/bridge/contract.ts` is one set of checks that all three implementations pass:

1. `about` returns the version of the core.
2. A request of an unknown type is answered with `bad_request`.
3. A request with an unknown field is answered with `bad_request`.
4. Forty requests made at the same time each get their own answer.
5. A response is plain data: what JSON can carry and nothing else. No object of a class, no
   function, no `undefined`, no number that is not finite.

It runs under Vitest against `FakeBridge` (`cargo xtask check`), and inside the built page in
Chrome against `WorkerBridge` and inside the built desktop app against `TauriBridge`
(`cargo xtask slow-check`, `tests/built/bridge-contract.test.mjs`). A difference between
implementations is fixed in the implementation.

The contract is tested itself: `ui/src/bridge/contract.test.ts` holds one wrong bridge for each
check, and each check fails on its own.

## Changing a message

Change the Rust type, run `cargo xtask generate-types`, and change this page in the same commit.
`cargo xtask check` fails while the TypeScript types differ from the Rust ones.
