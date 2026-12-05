---
name: implement
description: Coordinate implementing roadmap items and GitHub issues through background workers, one per issue, each in its own git worktree and PR. Use when the user asks to implement or fix an issue ("implement #12"), to work on the next roadmap items, or to merge the resulting PRs.
---

# Implementing issues: coordinator and workers

This session is the **coordinator**. It picks issues, dispatches one **worker** per issue,
reviews each worker's PR, and merges with the user's approval. Workers do the coding. The
coordinator keeps the overview and stays out of the files workers are editing.

## 1. Pick

1. Read the Status section and the **Now** marker in `docs/roadmap.md`, and run `gh pr list`.
2. Run `gh issue view <n>` for each candidate. Note its "Done when", its dependencies and the
   files it will touch.
3. Group the issues into **waves**. Issues in one wave touch disjoint files and don't depend on
   each other. Known shared files:
   - `crates/*/src/lib.rs`: one-line `mod`/`pub use` additions are fine in parallel and get
     resolved at merge.
   - The `Source` trait in `crates/sources`, and the server's router and app state.
   - `web/src/lib/api.ts` (the response types) and the layout.
   - The dependency lists in `Cargo.toml` and `web/package.json`.

   Anything heavier on a shared file waits for the earlier issue to merge.

Done when: every chosen issue is in a wave, and the user knows the waves.

## 2. Dispatch

For each issue in the current wave, start an `Agent` with `isolation: "worktree"` and
`run_in_background: true`. Use the brief in [WORKER.md](WORKER.md) with its placeholders filled
in. Give each worker its own `CARGO_TARGET_DIR` (`C:\t\u<issue>`) so parallel builds don't lock
each other.

While workers run, the coordinator works outside their files: docs, the roadmap, answering the
user. It never predicts a worker's result before its notification arrives.

## 3. Review

When a worker reports:

1. Read the PR diff (`gh pr diff <n>`) and check it against the issue's "Done when" and the
   ground rules in AGENTS.md:
   - Tests that would fail without the change.
   - No IO or async in `crates/core`.
   - No matching or verdict rules in `sources`, `server` or the frontend.
   - Source tests use fixtures and never touch the network.
   - Upstream limits and the User-Agent are respected.
   - No secrets in code, logs or responses.
   - The roadmap Status row is set.
   - An ADR for a design decision; README or SPEC updated for user-facing changes.
2. For UI changes: run the server and `pnpm --dir web dev` in the worker's worktree (or on the
   PR branch) and look at it in the browser.
3. CI must be green (`gh pr checks <n>`). A red check caused by the toolchain, not the PR, gets
   its own small fix PR first.
4. Problems go back to the same worker via `SendMessage`, so it keeps its context.

Done when: each PR is either ready or sent back with concrete fixes.

## 4. Merge

Merging is the user's call: present the ready PRs and the merge order, and ask.

1. When several PRs touch the same files, first merge them all into a scratch branch from
   `origin/main` and run the full check list from AGENTS.md on the combination. Text-clean
   merges can still break the build (two `mod` lines, two dependency bumps).
2. Merge in order with `gh pr merge <n> --merge`, checking `mergeStateStatus` is `CLEAN`
   before each.
3. Watch main's CI after the last merge.
4. Then start the next wave, and move the **Now** marker when a roadmap milestone is complete.

Done when: main is green, the roadmap Status matches what merged, and the user has a short
summary: the PRs, what each does, what to try on the site, and what's next.

## Gotchas

- Use the Bash tool for `gh`/`git` commands with quotes or `--jq`; PowerShell splits the
  arguments. Commit with `git commit -F <file>`, using a message file in the scratchpad.
- Each worktree needs its own `pnpm --dir web install`. The pnpm store is shared, so it's fast.
- Runs stuck "queued" with 0 jobs after a GitHub outage can't be cancelled or deleted. Ignore
  them; the next push starts a fresh run.
- The runners use the latest stable Rust. Run `rustup update stable` locally when CI's clippy
  disagrees with yours.
- Clean up a worker's worktree after its PR merges:
  1. Stop the dev server's `node` process and the `server` process (stopping the background
     task leaves them running), and any `rust-analyzer-proc-macro-srv` holding DLLs from the
     worktree's `target/`.
  2. Run `git worktree remove`.
  3. Delete what's left with `cmd /c rd /s /q "\\?\<full path>"`, because `node_modules`
     paths exceed MAX_PATH.
  4. Delete the local branches.
- Workers delete their own `CARGO_TARGET_DIR` after CI is green ([WORKER.md](WORKER.md)). A
  worker sent back for fixes rebuilds into it.
- After a merge, delete the target directories of the coordinator's own scratch combination
  checks. Never delete one a running worker still uses, or the main checkout's `target/`.
