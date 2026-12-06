# Contributing

Thanks for helping! Bug reports, ideas for sources and code are all welcome. Before larger
changes, read [SPEC.md](SPEC.md) (what the site does) and [ADR.md](ADR.md) (why things are the
way they are). Opening an issue to discuss is a good first step.

## Development setup

Prerequisites:

1. [Rust](https://rustup.rs) stable.
2. [Node.js](https://nodejs.org) LTS (24) and [pnpm](https://pnpm.io). The version is pinned in
   `web/package.json`.

From a fresh clone:

```bash
pnpm --dir web install        # frontend dependencies
cargo build --workspace       # Rust workspace
```

Run the app in two terminals:

```bash
cargo run -p server           # API on http://localhost:8080
pnpm --dir web dev            # UI on http://localhost:5173, proxies /api to the server
```

Open http://localhost:5173. To run the server alone, as in production, build the frontend
first: `pnpm --dir web build`, then `cargo run -p server` serves the page on
http://localhost:8080, with every non-`/api` path falling back to `index.html`.

The server reads its config from the environment (SPEC §8.3):

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `8080` | Port to listen on (all interfaces). |
| `STATIC_DIR` | `web/build` | The built frontend to serve. |

On Windows, if linking fails with `LNK1104`, set `CARGO_TARGET_DIR` to a short path.

### Everyday commands

| What | Command |
|---|---|
| Format Rust | `cargo fmt --all` |
| Lint Rust | `cargo clippy --workspace --all-targets -- -D warnings` |
| Test Rust | `cargo test --workspace` |
| Type check the frontend | `pnpm --dir web check` |
| Lint the frontend (ESLint + Prettier) | `pnpm --dir web lint` |
| Format the frontend | `pnpm --dir web format` |
| Test the frontend (vitest) | `pnpm --dir web test` |
| Build the frontend into `web/build` | `pnpm --dir web build` |

### Crate names

The core crate lives in `crates/core` but its package is `ubn-core` (library `ubn_core`), since
a crate called `core` would clash with Rust's built-in `core` crate. Run its tests with
`cargo test -p ubn-core`. The other packages are named after their folders: `sources` and
`server`.

### Frontend notes

The frontend uses SvelteKit 3: its config lives in `web/vite.config.ts` (there is no
`svelte.config.js`), and `src/lib` is imported as `#lib/…` (a `package.json` subpath import)
instead of `$lib`.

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
