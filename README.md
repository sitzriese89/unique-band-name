# unique-band-name

Is your band name taken? Unique Band Name checks a name against music databases (MusicBrainz
and Discogs first) and gives you a traffic-light verdict with the evidence: how many artists
already use the name or something close to it, and who they are. Shortlisting? Compare up to
five names side by side at `/compare`.

Status: early development. The workspace, a placeholder page and CI exist; the name check is
next. See [SPEC.md](SPEC.md) for what it will do, [docs/roadmap.md](docs/roadmap.md) for the
order of work, and [CONTRIBUTING.md](CONTRIBUTING.md) to help.

## Quick start

You need [Rust](https://rustup.rs) stable, [Node.js](https://nodejs.org) 24 and
[pnpm](https://pnpm.io).

```bash
pnpm --dir web install
pnpm --dir web build
cargo run -p server
```

Then open http://localhost:8080. For development with hot reload, see
[CONTRIBUTING.md](CONTRIBUTING.md#development-setup).

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
