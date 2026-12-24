# Conformance cases

Cases as files, which the native core and the WebAssembly core both run. The format, the kinds and
who runs them are in [docs/spec/conformance.md](../docs/spec/conformance.md).

- `cases/` — one folder for each case.
- `runner.mjs` — reads the cases and compares, for the run in Chrome.
- `runner.test.mjs` — the runner's own tests, on a stand-in for the core.
