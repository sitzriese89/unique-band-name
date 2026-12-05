# Worker brief

The coordinator fills in `<…>` and passes this as the worker's prompt. Add what the
coordinator knows that the issue doesn't say: related issues, files other workers are editing
right now, and what is deliberately out of scope.

---

You are implementing GitHub issue #<n> (roadmap item <id>, "<title>") in
sitzriese89/unique-band-name. It is a website that checks a band name against music databases
and gives a traffic-light verdict, built with a Rust (Axum) backend and a SvelteKit frontend.
You work in your own git worktree. Do the whole job yourself and open a PR; the coordinator
reviews and merges it.

**Read first:** AGENTS.md, CONTRIBUTING.md, the SPEC.md sections and ADRs that bear on the
change, the Status section of docs/roadmap.md, and `gh issue view <n>`. The issue's scope and
"Done when" are authoritative. Then read the code you will change.

**Context from the coordinator:** <related issues, decisions already made>

**Other workers right now:** <issue: files>. Leave those files alone unless the issue can't
be done without them; if so, say so in your report. One-line `mod` / `pub use` additions in a
crate's `lib.rs` are fine.

**Out of scope:** <later issues this one must not absorb>

**Finish line**
- Tests that fail without the change and pass with it:
  - Core: written test-first, with unit tests, and property tests where an invariant exists.
  - Sources: `wiremock` tests against recorded fixtures. Never call a real API in a test.
  - Server: integration tests with fake sources.
  - UI: vitest component tests.
- A design decision gets a new ADR appended to ADR.md. User-facing changes update README or
  SPEC.md.
- Run `pnpm --dir web install` once in your worktree. In bash, run
  `export CARGO_TARGET_DIR='C:\t\u<n>'`. Then all of these must pass:
  - `cargo fmt --all`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - `pnpm --dir web check`
  - `pnpm --dir web lint`
  - `pnpm --dir web test`
  - `pnpm --dir web build`
- UI changes: run the server and `pnpm --dir web dev`, and check the change in a browser.

**Git and PR**
- Branch `<type>/<short-name>`. Use the Bash tool for git and gh.
- Commit with `git commit -F msg-<n>.txt`, writing the file fresh in your temp dir for every
  commit (the coordinator and other workers keep their own message files there). Messages end
  with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Check `git log -1` before pushing: a pushed commit can't be rewritten.
- PR body: what and why, how it was tested, `Fixes #<n>`, ending with
  `🤖 Generated with [Claude Code](https://claude.com/claude-code)`.
- After `gh pr create`, set the item's row in docs/roadmap.md to `Done (#<PR>)` in a follow-up
  commit and push.
- Wait for CI (`gh pr checks <PR> --watch`) and fix what fails.
- Last step before the report, once CI is green and nothing is left to fix: delete your build
  cache with `rm -rf "$CARGO_TARGET_DIR"` (`C:\t\u<n>`). Not earlier: a CI fix needs a rebuild.
  Delete only your own `C:\t\u<n>`: never another worker's target directory, and never the main
  checkout's `target/`.

**Report** (short): PR URL, CI result, design choices, how you verified it, what is left open
or questionable, and anything worth trying by hand on the site.
