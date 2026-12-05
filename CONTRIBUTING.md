# Contributing

Thanks for helping! Bug reports, ideas for sources and code are all welcome. Before larger
changes, read [SPEC.md](SPEC.md) (what the site does) and [ADR.md](ADR.md) (why things are the
way they are). Opening an issue to discuss is a good first step.

## Development setup

Prerequisites:

1. [Rust](https://rustup.rs) stable.
2. [Node.js](https://nodejs.org) LTS (24) and [pnpm](https://pnpm.io). The version is pinned in
   `web/package.json`.

The exact commands are completed by the workspace scaffold (roadmap item M0.1).

## Project layout

```
crates/core/      pure logic: normalization, matching, verdict, variants (no IO)
crates/sources/   one client per external source, behind the Source trait
crates/server/    Axum app: API, cache, rate limits; serves the built frontend
web/              SvelteKit + TypeScript + Tailwind (static SPA)
docs/             roadmap, ideas, design notes
```

## Tests

- Core logic is written test-first, with unit tests and property tests.
- Source clients are tested against recorded fixtures with `wiremock`. Tests never call the
  real APIs (ADR-8).
- Server behaviour is tested with fake sources.
- The full check list is in [AGENTS.md](AGENTS.md#before-you-finish). CI runs it on every PR.

## Pull requests

- One topic per PR, with a short description of what and why.
- A design change? Add or supersede a record in [ADR.md](ADR.md) in the same PR.
- User-facing behaviour changed? Update README or SPEC.md.
- Finishes a roadmap item? Set its Status in [docs/roadmap.md](docs/roadmap.md) in the same PR.
- By contributing you agree that your contribution is dual-licensed under the project's
  MIT and Apache-2.0 licenses.

## Working with AI coding agents

[AGENTS.md](AGENTS.md) has the ground rules agents follow (`CLAUDE.md` points to it). Roadmap
items are implemented by background workers, one issue per worktree and PR, coordinated with
the `implement` skill in `.claude/skills/implement/`.
