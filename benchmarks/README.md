# Benchmarks

The harness that starts the built desktop app and loads the built page, the budgets, and the
numbers recorded for each machine. `docs/speed.md` holds the budgets with their status and the last
numbers.

**What is measured is the debug build** (`dist/debug/`): only it holds the code that reports. The
release build (`cargo xtask build --release`, `dist/release/`) is the same program and the same
page without that code, optimised alike, so the numbers hold for it; it cannot be measured itself.

```bash
cargo xtask build
```

```bash
cargo xtask benchmark
```

**Measuring opens windows on the screen:** the app 21 times and a Chrome window that loads the page
30 times. Leave the screen alone while it runs. A window that is hidden or not in front is drawn
less often by the system, which distorts the steps.

| Command | What it does |
|---|---|
| `cargo xtask benchmark` | Measures, compares each step with its budget and with the lowest number recorded for it on this machine, and fails if a step got worse by more than the noise |
| `cargo xtask benchmark --record` | The same, and appends the numbers to this machine's record. If a step got worse it fails all the same, and records nothing |
| `cargo xtask benchmark --record --accept <measure>` | Records although that step got worse, and names the step in the record. Only when the owner accepted the worse number. `--accept` may be given several times; it is refused for a step that did not get worse |
| `node benchmarks/run.mjs --twice` | Measures twice and says whether the two runs agree within the spread. Records nothing |

## What is measured

Every step is in milliseconds. For the app, since the harness started the program; for the page,
since the browser started to load it; for the core, the time one call took.

| Measure | What it is |
|---|---|
| `core.parse.document`, `core.parse.document-20k` | The core by itself parses the generated document of 2,007 lines, and the one of 20,004 lines, into blocks |
| `core.edit.document`, `core.edit.document-20k` | One keystroke in the middle of that document, in the core by itself, with its position in bytes: the operation, parsing the whole document again, and comparing the new list of blocks with the old one |
| `core.keystroke.document`, `core.keystroke.document-20k` | The same keystroke as the page sends it (since 0.1.3): with its position in UTF-16 code units, through the function the `Bridge` calls, each keystroke one letter further on. It is the number to set against the budget of a keystroke |
| `core.render-first-screen.document`, `core.render-first-screen.document-20k` | The first screenful of that document as HTML (since 0.1.4): the pieces of its first 40 top-level blocks, from a document that is parsed already |
| `core.render-one-block.document`, `core.render-one-block.document-20k` | One top-level block in the middle of that document as HTML (since 0.1.4), as after a change to it |
| `app.main` | The first line of the program's own code |
| `app.setup` | Tauri has started and hands over to the shell |
| `app.window` | The window, with its web view, is made: the call that makes it has returned. It is the number set against the budget "window on screen"; when the first picture is drawn is not measured (`docs/speed.md`) |
| `app.script` | The first line of the page's own code |
| `app.shell` | The shell is painted: the empty tree and the tab bar |
| `app.version` | The version, asked of the core through the `Bridge`, is painted |
| `app.bytes` | The size of the app |
| `page.first-visit.*` | The same steps for the page in Chrome, with nothing cached, served from this machine |
| `page.first-visit-20mbps.*` | The same on a connection of 20 Mbps with 20 ms of delay |
| `page.repeat-visit.version` | The same with everything cached |
| `page.download.bytes` | What a first visit downloads until everything is on screen, compressed as a web server would. The page's icon is not in it: the browser fetches it by itself, at a moment of its own. It is in the two measures below |
| `page.files.bytes`, `page.files.compressed.bytes` | Every file of the page, as it is and compressed |

The measures of the core are taken by a program of its own, `crates/handbuck-core/examples/measure.rs`,
which the harness compiles as the core is compiled for the desktop app and runs on the generated
corpus. **It is started five times**, and each start takes fifty runs of each measure after one
that is left out; the 250 runs of a measure are summarised together (see "Noise"). It opens no
window. It also says, without recording it, how long the operation alone took, in bytes and in
units. **The core as WebAssembly is not timed**: that
needs a way into the page's core that only measures, and the page has none.

Each start is a warm start. A cold start needs a restart of the machine and is measured only when
the owner asks. The first launch of the app after a build is left out: it pays for things no later
launch does.

## Noise

A step is summarised over its runs by its median, its lowest and highest value, and its **spread**:
the highest run minus the lowest **after the slowest and the fastest tenth of the runs are left
out**. With twenty launches that is two runs at each end, with ten visits one. One slow run can
therefore not widen the spread; it still shows in the highest value. The spread is what "noise"
means here.

- Two runs **agree** when their medians differ by no more than the larger of their spreads.
- A step is **worse** when its median is above the recorded median by more than the larger of the
  two spreads. For a painted step of the page one frame is added to that (below).
- **The noise is never taken as less than one step of the rounding** of either summary. A summary
  is rounded to a tenth of a millisecond. The record of 0.1.2 holds one keystroke in the core as
  0.7 ms with a spread of 0; a later run at 0.78 ms was "worse", for a difference the rounding of
  the record may have made by itself.

**The measures of the core keep three digits**, those their program prints, and their summary
says so (`"digits": 3`): a step of 0.7 ms rounded to a tenth could get a seventh slower unseen.

**The spread of a measure of the core holds more than one start of its program.** One start
differs from the next by more than its fifty runs differ among themselves: eight starts gave
medians from 0.638 to 0.738 ms for one keystroke, each with a spread of 0.02 to 0.11 ms, and
judged against the lowest of them one of the eight was "worse" with nothing changed. Summarised
over five starts, eight measurements gave medians from 0.650 to 0.672 ms with a spread of
0.07 ms each, and none was worse than another. A step of the app has no such trouble: each of
its twenty launches is a start of its own.

## What a number is compared with

**The lowest median recorded for that step on this machine**, not the last one. Compared only with
the record before it, a step that gets 30 ms slower in each of three versions would be "within the
noise" three times.

A worse number therefore fails the command until the code is faster again, or until **the owner
accepts it**. An accepted number is recorded with `--record --accept <measure>`: the record then
names the step in its `accepted` list, and the comparison for that step starts again at that
record. Earlier records are no longer looked at for it. Why the owner accepted it is written in
`docs/speed.md`.

The first record, of 0.1.0, was summarised when the spread was still the highest run minus the
lowest, and its runs were not kept. One visit of ten took 299 ms there and gave
`page.first-visit.version` a spread of 227 ms. A summary made that way has no `left_out`, and its
spread is not used: such a step is held to the spread of the new measurement alone.

Sizes are not times: a size is set beside the last record, so that what a version adds is stated,
and is held by its budget.

The numbers of one build still differ from one session to the next by more than the spread of
either when the machine is busy: three sessions measured the same build at 402, 461 and 491 ms for
the shell while the machine was in use. Measure on a machine that is doing nothing else. A run that
fails on a busy machine is run again on an idle one before anything is concluded from it.

**The steps of the page after its first line can move by a whole frame, and are allowed one**
(the owner, 2026-12-30). Such a step is reported when a frame of the screen is drawn, so it
lands on a frame and nowhere between two. The page's first line runs about 3 ms before the first
frame of a screen at 60 Hz is due. A visit that makes that frame reports its shell at about
34 ms, one that misses it at about 51, and every later step moves with it. Of eight measurements of
0.1.3 in one evening, four made the frame and four missed it; right after a build or the slow
tests it was missed more often than not, and on a machine that had rested it was made every time
(`docs/speed.md`, 0.1.3). The spread of ten visits, 4 to 12 ms, does not hold such a step.

So for the painted steps of the page in Chrome (`page.*.shell` and `page.*.version`) **the noise
is their spread and one frame, 16.7 ms, on top**: a run that landed a frame late differs from
the record by that frame and by its ordinary noise, 13 to 21 ms on the day it was measured. Two
frames late is worse. The page's first line, `page.first-visit.script`, waits for no frame and
is allowed none, and neither is any step of the app or of the core: what a slower page shows
first is its first line. What the allowance costs is that a slowdown of less than a frame in the
painted steps is not found by them. The frame is that of a screen at 60 Hz; on a faster screen
16.7 ms are more than one frame.

## Budgets

`budgets.json` holds the budgets that can be measured so far. A step over its budget is reported as
"over". It does not fail the command by itself: whether a missed budget stands is the owner's
decision, and `docs/speed.md` records it.

## Records

`records/` holds one file for each machine, named after its system and its processor, **never
after the machine's own name**, which may hold a person's name. Each record has the date, the
version, the commit and every measure, and `accepted` where the owner accepted a worse number.
Numbers are compared only with earlier numbers from the same machine.

```json
{
  "date": "2026-12-27",
  "version": "0.1.1",
  "commit": "0000000",
  "accepted": ["app.shell"],
  "measures": {
    "app.shell": { "runs": 20, "median": 402, "min": 384, "max": 420, "spread": 22, "left_out": 2 },
    "app.bytes": 3772447
  }
}
```

`left_out` is the number of runs left out of the spread at each end.

## How the app reports

The harness starts the debug build of the app with these variables set. Started without them, it
reports nothing, and the page is not told it is being measured. The release build reads none of
them.

| Variable | Meaning |
|---|---|
| `HANDBUCK_HARNESS_OUT` | The file the app appends its report to, as one line of JSON. Its presence switches the reporting on |
| `HANDBUCK_HARNESS_STARTED_AT` | When the harness started the program, in milliseconds since 1970 |
| `HANDBUCK_HARNESS_EXIT` | `1`: leave as soon as the report is written |
| `HANDBUCK_HARNESS_TASK` | What the page does before it reports: `contract` runs the `Bridge` contract, `policy` tries what the content security policy must refuse |

The report:

```json
{"version":"0.1.0","steps":{"main":5.1,"setup":116.9,"window":223.8,"script":363,"shell":412,"version":445},"info":{"version_shown":"Version 0.1.0"}}
```

`info.version_shown` is what was on screen, so that a step reached with an empty window is noticed.
The shell tells the page it is being measured by setting `window.__handbuckHarness` before the
page's code runs. In Chrome the driving script sets the same, and reads the report from
`window.__handbuckReport`.

## The harness's own tests

`harness/*.test.mjs` test the arithmetic, what a run ends with, the options, and the starting of a
program on a stand-in that opens no window. They are part of `cargo xtask check`.
