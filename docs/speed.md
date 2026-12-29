# Speed

Speed is the first priority of Handbuck. This page holds the budgets with their status, what runs
between launch and the first document, and the last numbers recorded for each machine. Every change
that could move a number updates it. How the numbers are taken is in
[benchmarks/README.md](../benchmarks/README.md).

**As of 0.1.2 no document is opened.** What can be measured is an empty app and an empty page: a
window, the shell (an empty tree and a tab bar), and the version asked of the core; and, since
0.1.2, the core by itself on the generated documents.

## Budgets

The aim is 0.5 s for a warm start and 1.0 s for a cold one, to the last-open document visible and
scrollable. Opening in about a second is an aim, not a pass-or-fail test. A budget that is missed
is stated here with its number and the reason, and the owner decides whether it stands.

### Opening, from launch

| Step | Budget | Status |
|---|---|---|
| Window on screen | 250 ms | Within: 218 ms (0.1.1), **measured at the moment the shell has made the window with its web view**, which is 32 ms under the budget. When the system has drawn the window's first picture is not measured; see "What the window number is". The budget was 150 ms until the owner moved it on 2026-12-24 |
| Shell painted: tabs, an empty tree | 450 ms | Within: 402 ms (0.1.1). The budget was 300 ms until the owner moved it on 2026-12-24 |
| The last-open document visible and scrollable | 600 ms | Not built yet |
| Fully interactive: typing, switching files | 1,000 ms | Not built yet. The empty app has everything on screen at 435 ms |
| The rest of the tree, the search index, diagrams | After that, in the background | Not built yet |

### In a session

| Action | Budget | Status |
|---|---|---|
| A change made outside the app, to its repaint | Under 100 ms | Not built yet |
| A keystroke, to its paint | One frame (16.7 ms at 60 Hz), in a 20,000-line document too | Not built yet. The core's part is measured since 0.1.2: 8.3 ms in the 20,000-line document when the whole document is parsed again; see "The core by itself" |
| Switching to another open document | Under 50 ms | Not built yet |
| Switching to another project | No slower than a warm start | Not built yet |
| The first screen of a 1 MB document | Under 200 ms | Not built yet |
| Finding a file by name in a project of 100,000 files | Results while typing | Not built yet |
| Memory after a day left open | Flat: no growth with hours of use | Not built yet |

### Size

| What | Budget | Status |
|---|---|---|
| The app | Under 15 MB | Within: 3.6 MB (0.1.1, macOS, the debug build). The program of the release build is 50 KB smaller |
| The browser version, downloaded before the first document shows | Under 1 MB compressed | Within: 55 KB (0.1.2), of which the core is about 45 KB; it was 47 KB in 0.1.1. The page's icon, 540 bytes, is fetched by the browser afterwards and is not in this number |
| The browser version, first visit at 20 Mbps, to everything on screen | Under 0.5 s | Within: 146 ms (0.1.1), with no document |

## Where the start goes

The warm start of the empty desktop app on the Mac below, 0.1.1, median of 20 launches:

| Reached at | Step | What the time before it is |
|---|---|---|
| 6 ms | The program's own first line | The system starting the program |
| 116 ms | Tauri hands over to the shell | Tauri and the system's application framework starting. None of it is Handbuck's code |
| 218 ms | The window, with its web view, is made | Creating the window and the system's web view |
| 347 ms | The page's own first line | The web view starting and loading the page from the app |
| 402 ms | The shell is painted | The interface starting, and the two frames it takes to know a paint happened |
| 435 ms | The version is painted | One request to the core and back, and its paint |

About 350 ms pass before any code of the page runs, and Handbuck decides almost none of it. The
first two budgets were 150 and 300 ms, set before any Tauri app was measured step by step; the
empty app missed both, and an earlier trial app had the same shape. Removing the app's default menu
was tried and changed nothing. The owner moved the two budgets to 250 and 450 ms on 2026-12-24.
What Handbuck can decide is everything after 347 ms, and the later budgets (600 ms to the document,
1,000 ms to fully interactive) are unchanged.

## The core by itself

Since 0.1.2 the core has the document model, and the benchmarks time it without a window, in the
build the desktop app ships, on the Mac below. Medians of 50 runs.

| What | 2,007 lines (0.2 MB) | 20,004 lines (2 MB) |
|---|---|---|
| Parsing the document into blocks, with the fingerprint of each | 0.7 ms | 7.4 ms |
| One keystroke in the middle: the operation, parsing the whole document again, comparing the two lists of blocks | 0.7 ms | 8.3 ms |
| Of that, the operation alone (not recorded; said by the measuring program) | 0.03 ms | 0.3 to 0.5 ms |

**What this decides.** Parsing a whole document again after every keystroke is affordable for a
document of a few thousand lines: under a millisecond. For the 20,000-line document it takes
half of a frame of 16.7 ms in the native core, before the answer crosses the `Bridge` and the
page paints. That may hold in the desktop app; it leaves little room. **In the browser it is not
known:** the core as WebAssembly is not timed (`benchmarks/README.md`), and WebAssembly usually
runs such code slower. The phase that builds the source editor measures it there first, and if
it does not fit, parses only around the edit or takes parsing off the path of a keystroke.

Parsing is nearly all of the cost, and nearly all of parsing is the parser itself. The text of a
document is one string ([decision 0003](adr/0003-the-text-of-a-document-is-one-string.md)); the
operation on it is a twentieth of the parse that follows.

None of this runs in the app yet: no window uses the document model, and nothing was added
between launch and the first document.

## What the window number is

The budget is named "window on screen". The number set against it, `app.window`, is taken in the
shell when the call that makes the window and its web view returns. That is the last moment the
shell itself can name. The system draws the window's first picture after it, and that moment is
not measured: the three systems report nothing alike for it, and measuring it on each would take
code of its own on each. The first picture with anything in it is the next step, "shell painted",
which is measured in the page.

So the 218 ms are a lower bound for "on screen", and the room under the budget is at most 32 ms.

## What runs between launch and the first document

Nothing may be added to this list without saying why.

1. In the debug build only: the shell reads one environment variable, to learn whether the
   benchmark harness started it. The release build reads none.
2. Tauri starts.
3. The shell makes the window and its web view. The window is made by the native side, not by the
   page.
4. The web view loads the page: one HTML file, one style sheet, one script. In the browser version
   also the worker's script and the core as WebAssembly, which load while the shell is painted, and
   the page's icon, which the browser fetches by itself once the page is there. A test holds a
   start of the built page, without the harness, to exactly these six files
   (`tests/built/starts-normally.test.mjs`).
5. The interface mounts the shell and asks the core for its version.

There is no document yet. Nothing is indexed, no history is read, no network is used, no update is
checked for.

## What a change must hold to

1. The budgets it touches were measured with the harness. A miss is stated with its number and the
   reason.
2. No number recorded earlier got worse by more than the noise. A step is compared with the lowest
   median recorded for it on the machine, not with the last one; a worse number stands only when
   the owner accepts it, and this page then says why.
3. Nothing new runs between launch and the first document, or the list above says why.
4. Nothing new works on the thread that draws for longer than a frame.
5. Anything heavy loads on first use, and a test shows it absent from the first load. So far that
   is the harness's own two files, which a normal start does not fetch
   (`tests/built/starts-normally.test.mjs`).
6. What it adds to the size of the app and of the page is stated.

## Recorded numbers

Every number here is of the debug build, the only one that can report its steps. The release
build is the same program and the same page without the code that reports, optimised alike
(`README.md`, "The two builds").

Numbers belong to a machine and are compared only with earlier numbers from the same machine. The
full records are in `benchmarks/records/`. Times are medians in milliseconds, with the spread in
brackets. For 0.1.0 the spread is the highest run minus the lowest. From 0.1.1 on the slowest and
the fastest tenth of the runs are left out of it, so that one slow run cannot widen it
([benchmarks/README.md](../benchmarks/README.md), "Noise").

No worse number has been accepted so far.

### Apple M2 Pro, macOS (`darwin-arm64-apple-m2-pro`)

| Version | Date | Window | Shell painted | Version painted | App | Page: shell, first visit | Page: everything, 20 Mbps | Page download |
|---|---|---|---|---|---|---|---|---|
| 0.1.0 | 2026-12-24 | 222 (24) | 402 (36) | 436 (35) | 3.6 MB | 53 (11) | 167 (19) | 46 KB |
| 0.1.1 | 2026-12-27 | 218 (14) | 402 (26) | 435 (24) | 3.6 MB | 37 (12) | 146 (8) | 47 KB |
| 0.1.2 | 2026-12-29 | 230 (19) | 420 (26) | 453 (26) | 3.6 MB | 34 (7) | 152 (12) | 55 KB |

| Version | Date | Parse, 2,007 lines | Keystroke, 2,007 lines | Parse, 20,004 lines | Keystroke, 20,004 lines |
|---|---|---|---|---|---|
| 0.1.2 | 2026-12-29 | 0.7 (0.3) | 0.7 (0) | 7.4 (0.3) | 8.3 (0.8) |

For 0.1.0 a second run on the same day agreed within the spread for every step: window 220, shell
402, version 436.

**The steps of the app are those of 0.1.0**, each within 6 ms.

**The steps of the page came out 14 to 20 ms lower than in 0.1.0**, and nothing that 0.1.1 changed
explains it: the page's first line runs at 13 ms as before, and what follows it is the same code.
Every step after the first line waits for frames of the screen, which here come every 16.7 ms, so
a window that the system draws a frame later moves all of them together. These are numbers of
another day, not of a faster page. They are now the lowest recorded, so later numbers of the page
are compared with them; if a later version measures the page 15 ms slower with no change of its
own to explain it, this is where to look first.

**What 0.1.1 adds in size.** To the app: nothing that shows, 3,772,447 bytes before and after; a
program grows by whole pages of 16 KB. To what a first visit of the page downloads until
everything is on screen: 452 bytes, 46,656 in all, for the page's larger script and its link to an
icon. The icon itself is 540 bytes more, fetched by the browser by itself afterwards. Replacing
the builder's folders made the core as WebAssembly 48 bytes smaller.

**0.1.2: no step got worse by more than the noise**, against the lowest record of each. The
steps of the app are 12 to 18 ms above 0.1.1 and inside their spread; the app is the same size
to the byte and no window uses the new code.

**A busy machine.** Before that record, the same build was measured four times in one afternoon.
Twice, right after two hours of compiling and testing on the machine, the window came at 258 and
261 ms and the shell at 444 and 453 ms, already 28 to 33 ms late at the moment Tauri hands over,
which is before any code of Handbuck runs; the command failed and recorded nothing. Twice, with
the machine left alone, they came at 225 and 230 ms, and 404 and 420 ms. Measure on a machine
that has been doing nothing for a while.

**What 0.1.2 adds in size.** To the app: nothing that shows, 3,772,447 bytes as before. To what
a first visit of the page downloads until everything is on screen: 8,048 bytes, 54,704 in all.
The core as WebAssembly grew by 26 KB, 8 KB compressed, for the document model. The parser is
not in the page yet, because nothing the page can ask for parses; it will come with the phase
that shows a document, and its size is to be stated then.

Not measured: a cold start after a restart of the machine, anything on Windows or Linux, and the
core as WebAssembly.
