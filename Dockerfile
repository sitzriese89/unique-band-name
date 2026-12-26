# One image with the server and the built frontend (ADR-1). Run it locally with compose.yaml
# (ADR-40).
#
#   docker build -t unique-band-name .
#   docker run --rm -p 8080:8080 unique-band-name     # then open http://localhost:8080
#
# Stages: `engine` builds the logo engine as WebAssembly, `web` builds the SPA with it,
# `rust-plan` and `rust` build the server (dependencies in their own cached layer), and the final
# stage is a slim Debian with just the binary and the files.
# The Rust and runtime stages share a Debian release, so the binary finds the same glibc.

# ---- The logo engine (ADR-58) ----------------------------------------------------------------
FROM rust:1-slim-trixie AS engine
WORKDIR /src
RUN rustup target add wasm32-unknown-unknown
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo build --locked -p ubn-logo-wasm --target wasm32-unknown-unknown --profile wasm

# ---- Frontend ------------------------------------------------------------------------------
FROM node:24-trixie-slim AS web
WORKDIR /src/web
COPY web/package.json web/pnpm-lock.yaml ./
# The pnpm version pinned in package.json's "packageManager" field (e.g. "pnpm@12.18.0").
RUN npm install --global "$(node -p "require('./package.json').packageManager")" \
    && pnpm install --frozen-lockfile
COPY web/ ./
# The logo styles' fonts and their licences are beside the crate that draws with them.
COPY crates/logo/fonts /src/crates/logo/fonts
COPY --from=engine /src/target/wasm32-unknown-unknown/wasm/ubn_logo_wasm.wasm src/lib/logo/engine.wasm
# Not `pnpm build`: that builds the engine first, and this stage has no Rust.
RUN pnpm exec vite build

# ---- Rust: the dependency plan ---------------------------------------------------------------
# Copies only the manifests, plus a stub for every lib.rs and main.rs, to /plan. Edits to the
# code leave /plan unchanged, so the dependency build below stays cached until a manifest or
# Cargo.lock changes. New crates need no change here.
FROM rust:1-slim-trixie AS rust-plan
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN set -eu; \
    mkdir /plan; \
    cp Cargo.toml Cargo.lock /plan/; \
    find crates -name Cargo.toml | while read -r manifest; do \
        mkdir -p "/plan/$(dirname "$manifest")"; cp "$manifest" "/plan/$manifest"; \
    done; \
    find crates -path '*/src/lib.rs' | while read -r f; do \
        mkdir -p "/plan/$(dirname "$f")"; : > "/plan/$f"; \
    done; \
    find crates -path '*/src/main.rs' | while read -r f; do \
        mkdir -p "/plan/$(dirname "$f")"; echo 'fn main() {}' > "/plan/$f"; \
    done

# ---- Rust: the server ------------------------------------------------------------------------
FROM rust:1-slim-trixie AS rust
WORKDIR /src
COPY --from=rust-plan /plan ./
RUN cargo build --release --locked -p server
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# COPY keeps the files' old timestamps; touch them so cargo rebuilds over the stubs.
RUN find crates -name '*.rs' -exec touch {} + \
    && cargo build --release --locked -p server \
    && cp target/release/server /usr/local/bin/server

# ---- Runtime ---------------------------------------------------------------------------------
FROM debian:trixie-slim
# ca-certificates for the outgoing HTTPS calls to MusicBrainz and Discogs.
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group --home-dir /app --no-create-home app \
    && mkdir -p /data \
    && chown app:app /data

COPY --from=rust /usr/local/bin/server /usr/local/bin/server
COPY --from=web /src/web/build /app/web
COPY --chmod=0755 docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh

WORKDIR /app
ENV PORT=8080 \
    STATIC_DIR=/app/web \
    DATABASE_PATH=/data/cache.sqlite
EXPOSE 8080
# The server shuts down gracefully on SIGINT (Ctrl+C).
STOPSIGNAL SIGINT
# The entrypoint starts as root only to hand a freshly mounted /data volume to the `app` user,
# then runs the server as `app`.
ENTRYPOINT ["/usr/local/bin/docker-entrypoint.sh"]
CMD ["server"]
