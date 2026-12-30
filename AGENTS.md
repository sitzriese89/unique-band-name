# Notes for AI coding agents

Unique Band Name: a website that checks a band name against music databases and returns a
traffic-light verdict with the evidence behind it. Rust (Axum) backend, SvelteKit + TypeScript
+ Tailwind frontend. What it does is specified in [SPEC.md](SPEC.md). Read [ADR.md](ADR.md)
before changing direction; [CONTRIBUTING.md](CONTRIBUTING.md) has the full developer guide.

Scope, order and status are in [docs/roadmap.md](docs/roadmap.md): one GitHub issue per item,
worked one issue per PR. Before picking or starting work, read its Status section and the
**Now** marker, and run `gh pr list` for what is already in review.

Issues are implemented by background workers, one per issue in its own worktree and PR, with
this session as coordinator that reviews every PR: use the `implement` skill. Its settings
(shared files, review checks) are in [.claude/workflow.yml](.claude/workflow.yml); each developer
sets the worker model and effort in `.env` (see [.env.example](.env.example)).

## Ground rules

- `crates/core` is pure logic: normalization, matching, verdict. No IO, no HTTP, no
  async, no Axum. Everything in it is unit-testable with `cargo test` (ADR-2).
- `crates/logo` draws logos and is pure in the same way; `crates/logo-wasm` is its thin edge
  for the browser (ADR-58), built by `pnpm --dir web engine` into a file that is not committed.
- `crates/sources` has one module per external source behind the `Source` trait. It turns an
  API's responses into core types. No matching or verdict rules in it.
- `crates/server` orchestrates: sources, cache, rate limits, API, static files. No matching
  rules in it.
- The frontend never computes matches or verdicts. It renders what the API returns.
- Tests never call real external APIs: source clients are tested against recorded fixtures
  with `wiremock` (ADR-8).
- Respect upstream limits: MusicBrainz at 1 request/s globally with a descriptive User-Agent,
  Discogs at 60/min (SPEC §3).
- Secrets (`DISCOGS_TOKEN`, …) come from the environment only. Never commit them; never send
  them to the browser.
- English only for UI text.
- Significant design decisions get a new ADR in `ADR.md` (append; supersede, don't rewrite).

## Before you finish

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm --dir web check      # svelte-check + tsc
pnpm --dir web lint
pnpm --dir web test       # vitest
pnpm --dir web build
```

New core behaviour needs tests that fail without the change. A new or changed source client
needs fixture tests. New API behaviour needs a server integration test. A PR that finishes a
roadmap item sets its Status row in `docs/roadmap.md` (rules in its Status section).

## Checking UI changes

- `cargo run -p server` (API on http://localhost:8080) and `pnpm --dir web dev` (UI on
  http://localhost:5173, proxies `/api` to the server). Open the UI in a browser.
- Without a `DISCOGS_TOKEN`, Discogs reports itself unavailable. The UI should show the
  partial result.
- On Windows, if linking fails with `LNK1104`, set `CARGO_TARGET_DIR` to a short path.
