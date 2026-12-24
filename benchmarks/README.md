# Benchmarks

The harness that starts the built desktop app and loads the built page, the budgets, and the
numbers recorded for each machine. `docs/speed.md` holds the budgets with their status and the last
numbers.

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
| `cargo xtask benchmark` | Measures, compares with the budgets and with the last record of this machine, and fails if a step got worse by more than the noise |
| `cargo xtask benchmark --record` | The same, and appends the numbers to this machine's record |
| `node benchmarks/run.mjs --twice` | Measures twice and says whether the two runs agree within the spread |

## What is measured

Every step is in milliseconds. For the app, since the harness started the program; for the page,
since the browser started to load it.

| Measure | What it is |
|---|---|
| `app.main` | The first line of the program's own code |
| `app.setup` | Tauri has started and hands over to the shell |
| `app.window` | The window, with its web view, is made |
| `app.script` | The first line of the page's own code |
| `app.shell` | The shell is painted: the empty tree and the tab bar |
| `app.version` | The version, asked of the core through the `Bridge`, is painted |
| `app.bytes` | The size of the app |
| `page.first-visit.*` | The same steps for the page in Chrome, with nothing cached, served from this machine |
| `page.first-visit-20mbps.*` | The same on a connection of 20 Mbps with 20 ms of delay |
| `page.repeat-visit.version` | The same with everything cached |
| `page.download.bytes` | What a first visit downloads, compressed as a web server would |
| `page.files.bytes`, `page.files.compressed.bytes` | Every file of the page, as it is and compressed |

Each start is a warm start. A cold start needs a restart of the machine and is measured only when
the owner asks. The first launch of the app after a build is left out: it pays for things no later
launch does.

## Noise

A step is summarised over its runs by its median, its lowest and highest value, and its **spread**:
highest minus lowest. The spread is what "noise" means here.

- Two runs **agree** when their medians differ by no more than the larger of their spreads.
- A step is **worse** than its last record when its median is above the recorded median by more
  than the larger of the two spreads.

A busy machine widens the spread, which makes the comparison more forgiving, not less. Numbers
worth recording are taken on a machine that is doing nothing else.

## Budgets

`budgets.json` holds the budgets that can be measured so far. A step over its budget is reported as
"over". It does not fail the command by itself: whether a missed budget stands is the owner's
decision, and `docs/speed.md` records it.

## Records

`records/` holds one file for each machine, named after its system and its processor, **never
after the machine's own name**, which may hold a person's name. Each record has the date, the
version, the commit and every measure. Numbers are compared only with earlier numbers from the same
machine.

## How the app reports

The harness starts the app with these variables set. Started without them, the app reports nothing,
and the page is not told it is being measured.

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

`harness/*.test.mjs` test the arithmetic and the starting of a program on a stand-in that opens no
window. They are part of `cargo xtask check`.
