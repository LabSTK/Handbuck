# 0001 — The interface is written with Preact

**Date:** 2026-12-24
**Status:** accepted
**Decided by:** the owner

## The question

The interface needs a small framework for everything that is not the rendered view or the source
editor: the project tree, the tab bar, later the palette and the settings. Svelte and Preact were
the two candidates. P00 built the same skeleton of the shell (an empty tree, a tab bar, the line
with the version) with each, and once with no framework as the zero line, and measured them in the
built desktop app and in the built page.

## What was measured

On an Apple M2 Pro, macOS, on 2026-12-24. Each number for the app is the median of 20 warm
launches; for the page, of 10 first visits in Chrome.

|  | No framework | Preact 11.3.0 | Svelte 5.63.0 |
|---|---|---|---|
| The page's own script, compressed | 1.6 KB | 5.7 KB | 12.9 KB |
| What a first visit downloads, in all | 41.8 KB | 46.2 KB | 54.0 KB |
| Shell painted in the app, the best median of three runs | 407 ms | 402 ms | 404 ms |
| Shell painted in the app, the other two medians | 410, 483 ms | 461, 491 ms | 423, 480 ms |
| Shell painted in the page, first visit | 35 ms | 35 ms | 36 ms |
| Packages added | 0 | 1, with no dependencies | 3, which bring 17 more into the lock file |

The machine was in use while this was measured, so the medians of the same build moved by up to
80 ms between runs. The frameworks differ by less than that: **no difference in time could be
measured.** The difference in size is real and small against a budget of 1 MB.

## The options

1. **Svelte.** Components are `.svelte` files that a build plugin compiles. A change redraws only
   the piece of the page that changed, without the author doing anything. The TypeScript compiler
   and the linter do not read `.svelte` files, so a second type checker joins the check and the
   templates stay unlinted. Three packages, and its compiled output grows with every component.
2. **Preact.** Components are ordinary TypeScript with JSX, checked by the TypeScript compiler and
   the linter that are already in the check. One package with no dependencies, and no build plugin.
   A change runs the component again and compares the result with what is on the page, so a long
   list that is written carelessly redoes all its rows on every change.
3. **No framework.** The smallest. Every update of the page is written by hand, which is where
   mistakes in a tree, tabs and a palette would come from.

## The decision

Preact. With no measurable difference in speed, it is the smaller of the two, adds one package
instead of twenty, and keeps the whole interface under the same checks as the rest of the code.
It is written in the style of React, which is the most widely known.

All three are under the MIT licence; the licence did not separate them.

## What follows

- The shell is `ui/src/shell/mount.tsx`. The Svelte build and the build without a framework were
  removed after the measurement.
- **Long lists need deliberate care.** The project tree and anything else that can hold thousands
  of rows is windowed, as the rendered view is, and its rows are components that are redone only
  when their own data changes. The phase that builds the tree shows this with a test on a large
  project.
- The rendered view and the source editor are not Preact components. Preact hosts them and stays
  out of what they draw.
- Worth opening again if a later phase measures the interface, and not the web view or the core,
  as what makes a step miss its budget.
