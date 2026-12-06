#!/usr/bin/env node
// Release gate: checks that a release tag, the versions in the repository and CHANGELOG.md
// agree, before the release workflow deploys anything.
//
//   node scripts/check-release.mjs v0.1.0
//
// The tag defaults to $GITHUB_REF_NAME; `--root <dir>` checks another checkout (default: this
// one). Versions checked: root Cargo.toml [workspace.package], each workspace crate (and its
// Cargo.lock entry) and web/package.json. CHANGELOG.md needs a non-empty `## [X.Y.Z]` section.
// Exit code 0 when everything agrees, 1 otherwise (one line per problem), 2 on bad usage.
// Self-test: node --test scripts/check-release.test.mjs

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

// SemVer 2.0 version (no leading zeros), optionally with pre-release and build metadata.
const SEMVER =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$/;

/** `v1.2.3` → `1.2.3`; throws on anything that isn't `v` + a SemVer version. */
export function versionFromTag(tag) {
  if (typeof tag !== 'string' || !tag.startsWith('v') || !SEMVER.test(tag.slice(1))) {
    throw new Error(`tag "${tag}" is not "v" followed by a SemVer version (e.g. v0.1.0)`);
  }
  return tag.slice(1);
}

/** Splits TOML text at `[table]` / `[[array]]` headers into `[{ header, body }]`. */
function tomlSections(text) {
  const sections = [];
  let current = { header: '', lines: [] };
  sections.push(current);
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.replace(/\s+#.*$/, '').trim();
    const header = /^\[\[?\s*([^\]]+?)\s*\]\]?$/.exec(line);
    if (header) {
      current = { header: header[1], lines: [] };
      sections.push(current);
    } else {
      current.lines.push(line);
    }
  }
  return sections.map((s) => ({ header: s.header, body: s.lines.join('\n') }));
}

function section(sections, header) {
  return sections.find((s) => s.header === header)?.body;
}

function tomlString(body, key) {
  return new RegExp(`^${key}\\s*=\\s*"([^"]*)"$`, 'm').exec(body)?.[1];
}

/** The `version` of a TOML table body: `{ version }`, `{ inherited: true }` or `{}`. */
function tomlVersion(body) {
  if (/^version\s*\.\s*workspace\s*=\s*true$/m.test(body)) return { inherited: true };
  if (/^version\s*=\s*\{\s*workspace\s*=\s*true\s*\}$/m.test(body)) return { inherited: true };
  const version = tomlString(body, 'version');
  return version === undefined ? {} : { version };
}

/**
 * Every place in the repository at `root` that declares the app's version, as
 * `{ source, version }`, and the problems that made a place unreadable, as `errors`.
 */
export function collectVersions(root) {
  const found = [];
  const errors = [];
  const rel = (p) => relative(root, p).split('\\').join('/');
  const read = (p) => readFileSync(p, 'utf8');

  // Root Cargo.toml: [workspace.package] version, inherited by the crates.
  const rootToml = tomlSections(read(join(root, 'Cargo.toml')));
  const workspaceVersion = tomlVersion(section(rootToml, 'workspace.package') ?? '').version;
  if (workspaceVersion === undefined) {
    errors.push('Cargo.toml: no [workspace.package] version');
  } else {
    found.push({ source: 'Cargo.toml [workspace.package]', version: workspaceVersion });
  }

  // Each workspace crate's own version (if it doesn't inherit) and its Cargo.lock entry.
  const workspace = section(rootToml, 'workspace') ?? '';
  const members = /^members\s*=\s*\[([^\]]*)\]/m.exec(workspace)?.[1] ?? '';
  const lockPath = join(root, 'Cargo.lock');
  const lock = existsSync(lockPath) ? tomlSections(read(lockPath)) : [];
  for (const [, member] of members.matchAll(/"([^"]+)"/g)) {
    const manifest = join(root, member, 'Cargo.toml');
    const pkg = section(tomlSections(read(manifest)), 'package');
    if (pkg === undefined) continue;
    const v = tomlVersion(pkg);
    if (v.version !== undefined) {
      found.push({ source: `${rel(manifest)} [package]`, version: v.version });
    } else if (!v.inherited) {
      errors.push(`${rel(manifest)}: no [package] version`);
    }
    const name = tomlString(pkg, 'name');
    if (lock.length > 0 && name !== undefined) {
      const entries = lock.filter(
        (s) =>
          s.header === 'package' &&
          tomlString(s.body, 'name') === name &&
          tomlString(s.body, 'source') === undefined,
      );
      if (entries.length === 0) errors.push(`Cargo.lock: no entry for workspace crate "${name}"`);
      for (const e of entries) {
        found.push({ source: `Cargo.lock (${name})`, version: tomlString(e.body, 'version') });
      }
    }
  }

  // web/package.json
  const webVersion = JSON.parse(read(join(root, 'web', 'package.json'))).version;
  if (typeof webVersion === 'string') {
    found.push({ source: 'web/package.json', version: webVersion });
  } else {
    errors.push('web/package.json: no "version"');
  }

  return { found, errors };
}

/**
 * The body of the `## [<version>]` section of a Keep a Changelog file (heading forms
 * `## [1.2.3] - 2026-01-31`, `## [v1.2.3]`, `## 1.2.3`), up to the next `## ` heading,
 * or `undefined` when there is no such section.
 */
export function changelogSection(text, version) {
  const escaped = version.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const heading = new RegExp(`^##\\s+\\[?v?${escaped}\\]?(?:\\s|$)`);
  const lines = text.split(/\r?\n/);
  const start = lines.findIndex((l) => heading.test(l));
  if (start === -1) return undefined;
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((l) => /^##\s/.test(l) || /^\[[^\]]+\]:\s/.test(l));
  return (end === -1 ? rest : rest.slice(0, end)).join('\n').trim();
}

/**
 * Checks a release tag against the repository at `root`. Returns `{ version, errors }`; the
 * release may go ahead when `errors` is empty.
 */
export function checkRelease(root, tag) {
  let version;
  try {
    version = versionFromTag(tag);
  } catch (e) {
    return { errors: [e.message] };
  }
  const { found, errors } = collectVersions(root);
  for (const { source, version: v } of found) {
    if (v !== version) errors.push(`${source}: version is "${v}", tag ${tag} needs "${version}"`);
  }

  const changelog = join(root, 'CHANGELOG.md');
  if (!existsSync(changelog)) {
    errors.push('CHANGELOG.md: missing');
  } else {
    const notes = changelogSection(readFileSync(changelog, 'utf8'), version);
    if (notes === undefined) errors.push(`CHANGELOG.md: no "## [${version}]" section`);
    else if (notes === '') errors.push(`CHANGELOG.md: the "## [${version}]" section is empty`);
  }
  return { version, errors };
}

const USAGE = 'usage: node scripts/check-release.mjs [<tag>] [--root <dir>]';

function main(argv) {
  let parsed;
  try {
    parsed = parseArgs({
      args: argv,
      allowPositionals: true,
      options: { root: { type: 'string' } },
    });
  } catch (e) {
    console.error(`${e.message}\n${USAGE}`);
    return 2;
  }
  const { values, positionals } = parsed;
  const tag = positionals[0] ?? process.env.GITHUB_REF_NAME;
  if (!tag || positionals.length > 1) {
    console.error(USAGE);
    return 2;
  }
  const root = resolve(values.root ?? join(dirname(fileURLToPath(import.meta.url)), '..'));
  const { version, errors } = checkRelease(root, tag);
  if (errors.length > 0) {
    console.error(`Release check failed for ${tag}:`);
    for (const e of errors) console.error(`  - ${e}`);
    return 1;
  }
  console.log(`Release check passed: ${tag} (version ${version})`);
  return 0;
}

const invokedDirectly =
  process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (invokedDirectly) process.exitCode = main(process.argv.slice(2));
