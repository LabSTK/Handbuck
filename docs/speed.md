# Speed

Speed is the first priority of Handbuck. This page holds the budgets with their status, what runs
between launch and the first document, and the last numbers recorded for each machine. Every change
that could move a number updates it. How the numbers are taken is in
[benchmarks/README.md](../benchmarks/README.md).

**As of 0.1.4 no document is opened.** What can be measured is an empty app and an empty page: a
window, the shell (an empty tree and a tab bar), and the version asked of the core; and the core
by itself on the generated documents: the document model since 0.1.2, and a document's blocks
as HTML since 0.1.4.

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
| A keystroke, to its paint | One frame (16.7 ms at 60 Hz), in a 20,000-line document too | Not built yet. The core's part is measured since 0.1.2, and since 0.1.3 as the page will send it: 7.3 ms in the 20,000-line document when the whole document is parsed again; see "The core by itself" |
| Switching to another open document | Under 50 ms | Not built yet |
| Switching to another project | No slower than a warm start | Not built yet |
| The first screen of a 1 MB document | Under 200 ms | Not built yet |
| Finding a file by name in a project of 100,000 files | Results while typing | Not built yet |
| Memory after a day left open | Flat: no growth with hours of use | Not built yet |

### Size

| What | Budget | Status |
|---|---|---|
| The app | Under 15 MB | Within: 3.6 MB (0.1.1, macOS, the debug build). The program of the release build is 50 KB smaller |
| The browser version, downloaded before the first document shows | Under 1 MB compressed | Within: 160 KB (0.1.4), of which the core is about 150 KB; it was 55 KB in 0.1.3, before the Markdown parser was in the page. The page's icon, 540 bytes, is fetched by the browser afterwards and is not in this number |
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
build the desktop app ships, on the Mac below. The numbers are those of 0.1.3: medians of 250
runs, fifty in each of five starts of the measuring program.

| What | 2,007 lines (0.2 MB) | 20,004 lines (2 MB) |
|---|---|---|
| Parsing the document into blocks, with the fingerprint of each | 0.77 ms as the benchmark takes it, 0.65 ms on a machine at speed (below) | 7.1 ms |
| One keystroke in the middle, with its position in bytes: the operation, parsing the whole document again, comparing the two lists of blocks | 0.69 ms | 7.2 ms |
| **The same keystroke as the page sends it**, with its position in UTF-16 code units | 0.66 ms | 7.3 ms |
| Of that, the operation alone (not recorded; said by the measuring program) | 0.002 ms in bytes, 0.004 ms in units | 0.02 ms in either |

**What this decides.** Parsing a whole document again after every keystroke is affordable for a
document of a few thousand lines: under a millisecond. For the 20,000-line document it takes
7.3 ms of a frame of 16.7 ms in the native core, before the answer crosses the `Bridge` and the
page paints. That may hold in the desktop app; it leaves little room. **In the browser it is not
known:** the core as WebAssembly is not timed (`benchmarks/README.md`), and WebAssembly usually
runs such code slower. The phase that builds the source editor measures it there first, and if
it does not fit, parses only around the edit or takes parsing off the path of a keystroke.

Parsing is nearly all of the cost, and nearly all of parsing is the parser itself. The text of a
document is one string ([decision 0003](adr/0003-the-text-of-a-document-is-one-string.md)); the
operation on it is a three-hundredth of the parse that follows.

**The keystroke that is measured is the one the page sends** (since 0.1.3). Until then the
benchmark called the function that takes positions in bytes; across the `Bridge` a position
comes in UTF-16 code units, and converting it read the whole document for a table: 1.5 to 2.0 ms
in the 20,004-line document, which made that keystroke 8.5 to 9.1 ms where the one in bytes took
7.2 to 7.7. The document now keeps the place where the last operation ended, in both units, and
converts the next position from there. Typing costs the same in either form.

**The parse of the small document is the first thing a start of the measuring program does**, in
its first 35 ms, and the machine is not at speed yet: it reads 0.63 to 0.68 ms when the starts
follow each other at once, and 0.77 to 1.0 ms after half a second of rest or when cargo starts
the program, as the benchmark does. The number recorded for it, 0.77 ms, is therefore above
what parsing takes, and its spread is wide. The parse got faster in 0.1.3, not slower: the
document of 20,004 lines, which runs long enough, shows it (7.4 ms in the record of 0.1.2, 7.1
in that of 0.1.3, and 6.8 to 6.9 in six other measurements of that evening). The measuring
program should run for a while before its first measure; that is not done yet.

### A document's blocks as HTML

Since 0.1.4 the core turns blocks into HTML, and two measures time it, on a document that is
parsed already. The numbers are those of 0.1.4: medians of 250 runs.

| What | 2,007 lines (0.2 MB) | 20,004 lines (2 MB) |
|---|---|---|
| The first screenful as HTML: the pieces of the first 40 top-level blocks | 0.39 ms | 3.3 ms |
| One block in the middle as HTML, as after a change to it | 0.44 ms | 4.6 ms |

**One block costs most of a parse.** A link, a footnote and the name of a heading belong to the
whole document, and the parser reads all of it before it reports the first block; the core does
not guess at what a block would be by itself. For the first screenful the core stops listening
when the screenful is written, which is why it is cheaper than a block in the middle. Writing
the HTML itself is a small part of either number.

**What this decides.** For a document of a few thousand lines nothing: half a millisecond. In
the 20,004-line document a keystroke is 7.7 ms to apply, parse again and compare, and 4.6 ms
more to write the block that changed: 12.3 ms of a frame of 16.7 ms in the native core, before
the answer crosses the `Bridge` and the page paints. The two steps each parse the document, so
one parse of the two can be saved by doing them in one pass; that is not built. The phase that
builds the source editor measures this in the browser first, where it is not known, as it
has to for parsing.

None of this runs in the app yet: no window uses the document model or the renderer, and
nothing was added between launch and the first document. **It is in the page's core**, which is
why the page downloads more (below).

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

One worse number has been accepted so far: the page's first visit on a line of 20 Mbps, in 0.1.4 (below).

### Apple M2 Pro, macOS (`darwin-arm64-apple-m2-pro`)

| Version | Date | Window | Shell painted | Version painted | App | Page: shell, first visit | Page: everything, 20 Mbps | Page download |
|---|---|---|---|---|---|---|---|---|
| 0.1.0 | 2026-12-24 | 222 (24) | 402 (36) | 436 (35) | 3.6 MB | 53 (11) | 167 (19) | 46 KB |
| 0.1.1 | 2026-12-27 | 218 (14) | 402 (26) | 435 (24) | 3.6 MB | 37 (12) | 146 (8) | 47 KB |
| 0.1.2 | 2026-12-29 | 230 (19) | 420 (26) | 453 (26) | 3.6 MB | 34 (7) | 152 (12) | 55 KB |
| 0.1.3 | 2026-12-30 | 218 (17) | 401 (10) | 435 (10) | 3.6 MB | 55 (6), a frame late: see below | 168 (7), a frame late | 55 KB |
| 0.1.4 | 2027-01-02 | 219 (18) | 403 (31) | 437 (31) | 3.6 MB | 34 (4) | **202 (7), accepted: see below** | **160 KB** |

The core by itself. "Keystroke" is the one with its position in bytes; "as the page sends it" is
measured since 0.1.3. From 0.1.3 on these are kept with three digits and summarised over five
starts of the measuring program ([benchmarks/README.md](../benchmarks/README.md), "Noise").

| Version | Date | Parse, 2,007 lines | Keystroke, 2,007 lines | As the page sends it | Parse, 20,004 lines | Keystroke, 20,004 lines | As the page sends it |
|---|---|---|---|---|---|---|---|
| 0.1.2 | 2026-12-29 | 0.7 (0.3) | 0.7 (0) | | 7.4 (0.3) | 8.3 (0.8) | |
| 0.1.3 | 2026-12-30 | 0.770 (0.183) | 0.688 (0.094) | 0.661 (0.102) | 7.085 (0.566) | 7.233 (0.981) | 7.290 (0.956) |
| 0.1.4 | 2027-01-02 | 0.889 (0.288) | 0.753 (0.071) | 0.732 (0.060) | 7.521 (0.297) | 7.695 (0.779) | 7.653 (0.569) |

A document's blocks as HTML, measured since 0.1.4.

| Version | Date | First screenful, 2,007 lines | One block, 2,007 lines | First screenful, 20,004 lines | One block, 20,004 lines |
|---|---|---|---|---|---|
| 0.1.4 | 2027-01-02 | 0.393 (0.031) | 0.435 (0.032) | 3.274 (0.257) | 4.562 (0.292) |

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

**0.1.3: no step got worse by more than the noise**, against the lowest record of each. The
steps of the app are those of 0.1.1, each within 3 ms. The page's own first line runs at 10.6 ms
in this record, and at about 13 ms in the other measurements. Its painted steps are 15 to 22 ms above their lowest record, which is one frame of the screen and
is allowed them since this version (below). The core is faster: parsing the document of 20,004
lines takes 7.1 ms where it took 7.4, because a block's footnotes are no longer searched for in
its text, and a keystroke there 7.2 ms where it took 8.3.

**The page's steps sit a hair before a frame.** The benchmark measured 0.1.3 eight times that
evening. In four of them the page's shell was painted at about 34 ms, as in 0.1.1 and 0.1.2; in
the other four at 54 to 60 ms, as in 0.1.0, and every later step was late with it. The record
above is one of the late four. The page had not changed: no file of the interface differs from
0.1.2 but the worker's few lines for a core that stops, and the page of 0.1.2, built again and
measured beside the page of 0.1.3 as it was before those lines, on the same screen, gave the
same numbers (shell 32.4 and
33.6 ms, everything at 20 Mbps 146.8 and 150.9). The page's own first line runs at about 13 ms,
and the first frame of a screen at 60 Hz is due at 16.7 ms: a visit makes that frame, and
reports its shell at about 34 ms, or misses it and reports about 51. What decides it for a whole
run was not found. Right after a build or the slow tests the page missed its frame in four runs
and made it in three; on a machine that had rested for some minutes it made it every time. This
is what 0.1.0 and 0.1.1 saw from one day to another without knowing why. A spread of ten visits,
4 to 12 ms, does not hold a step of a whole frame, so the benchmark failed on it three times.

**The owner decided on 2026-12-30 that these steps may move by one frame.** For the painted
steps of the page in Chrome the benchmark adds one frame, 16.7 ms, to their noise; two frames
late is still worse. It costs sharpness: a slowdown of less than a frame in those steps is no
longer found by them. The page's first line waits for no frame and is held as before, and so
are the app and the core ([benchmarks/README.md](../benchmarks/README.md), "Noise"). The record
of 0.1.3 and the `slow-check` before it both passed with the page a frame late.

**What 0.1.3 adds in size.** To the app: nothing, 3,772,447 bytes as before. To what a first
visit of the page downloads until everything is on screen: 36 bytes less, 54,668 in all. The
core as WebAssembly is 119,239 bytes where it was 119,421: the fixes made it 514 bytes smaller,
and checking its arithmetic 332 larger. The worker's lines for a core that stops are 167 bytes
more. The parser is still not in the page.

**The core's arithmetic is checked in these numbers** (the owner, 2026-12-30;
[decision 0004](adr/0004-the-core-checks-its-arithmetic-in-the-builds-that-ship.md)). What the
checks cost was measured apart, three times with them and three times without, five starts
each: every difference in time was inside the noise (a keystroke in the document of 20,004 lines
7.24 against 7.21 ms), the app was the same size to the byte, and the page's core 332 bytes
larger.

Not measured: a cold start after a restart of the machine, anything on Windows or Linux, and the
core as WebAssembly.

**One worse number was accepted, in 0.1.4** (the owner, 2027-01-02): a first visit of the page
on a line of 20 Mbps, to everything on screen, takes 202 ms where the lowest record was 146 ms
(0.1.1). Nothing got slower: the page downloads 105 KB more, which at 20 Mbps is 42 ms, and the
step lands a frame later for it. The 105 KB are the Markdown parser. Until 0.1.4 nothing the
page could ask of its core needed the parser, so the build left it out; since 0.1.4 the page's
core runs the rendering cases, and the page needs the parser for any document it will show. The
budget for that step is 500 ms. It is recorded as accepted, so later versions are compared with
202 ms for it.

**What 0.1.4 adds in size.** To the app: nothing, 3,772,447 bytes as before; no window calls
the renderer, so the program does not hold it. To what a first visit of the page downloads
until everything is on screen: 104,913 bytes, 159,581 in all. The files of the page are 438,243
bytes, 293,885 more. Nearly all of it is the parser, with its tables of the characters HTML
names and of how Unicode folds capitals. **The reader of raw HTML, which a sanitiser library
would have been in its place, is 14 KB of the core as WebAssembly, 6 KB compressed**: the core
was built once without it to measure that (451,155 bytes with it and 436,846 without, before
the step that prepares it for the page).

**The other numbers of 0.1.4** are within the noise of the lowest records. The core's numbers
for parsing and for a keystroke came out 0.07 to 0.46 ms above those of 0.1.3, inside their
spread; parsing does a little more since 0.1.4, because it gathers what every heading reads as
and gives it its name.
