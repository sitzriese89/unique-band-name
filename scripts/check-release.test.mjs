// Self-test for check-release.mjs: node --test scripts/check-release.test.mjs
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  changelogSection,
  checkRelease,
  collectVersions,
  versionFromTag,
} from './check-release.mjs';

const repoRoot = join(dirname(fileURLToPath(import.meta.url)), '..');
const script = join(repoRoot, 'scripts', 'check-release.mjs');
const temp = mkdtempSync(join(tmpdir(), 'check-release-'));
after(() => rmSync(temp, { recursive: true, force: true }));

const CHANGELOG = `# Changelog

## [Unreleased]

- Work in progress.

## [1.2.3] - 2026-01-31

### Added

- Everything.

## [1.2.2] - 2026-01-01

- Older.

[1.2.3]: https://example.com/v1.2.3
`;

/** A minimal copy of this repository's layout where every version is `version`. */
function fixture(name, version = '1.2.3', overrides = {}) {
  const root = join(temp, name);
  const crates = ['ubn-core', 'sources', 'server'];
  const files = {
    'Cargo.toml': `[workspace]\nresolver = "3"\nmembers = ["crates/core", "crates/sources", "crates/server"]\n\n[workspace.package]\nversion = "${version}" # the app version\nedition = "2024"\n\n[workspace.dependencies]\nserde = { version = "1.0" }\n`,
    'crates/core/Cargo.toml': `[package]\nname = "ubn-core"\nversion.workspace = true\n`,
    'crates/sources/Cargo.toml': `[package]\nname = "sources"\nversion = { workspace = true }\n`,
    'crates/server/Cargo.toml': `[package]\nname = "server"\nversion.workspace = true\n\n[dependencies]\nserde = { version = "1" }\n`,
    'web/package.json': JSON.stringify({ name: 'unique-band-name-web', version }),
    'Cargo.lock': [
      'version = 4',
      ...crates.map((n) => `[[package]]\nname = "${n}"\nversion = "${version}"\n`),
      '[[package]]\nname = "serde"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n',
    ].join('\n\n'),
    'CHANGELOG.md': CHANGELOG,
    ...overrides,
  };
  for (const [path, content] of Object.entries(files)) {
    if (content === null) continue;
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), content);
  }
  return root;
}

describe('versionFromTag', () => {
  test('strips the v', () => {
    assert.equal(versionFromTag('v0.1.0'), '0.1.0');
    assert.equal(versionFromTag('v0.1.0-dev'), '0.1.0-dev');
  });
  test('rejects tags that are not v + SemVer', () => {
    for (const tag of ['0.1.0', 'v0.1', 'v01.0.0', 'v0.1.0-', 'release-0.1.0', 'V0.1.0', '']) {
      assert.throws(() => versionFromTag(tag), /not "v" followed by a SemVer version/, tag);
    }
  });
});

describe('changelogSection', () => {
  test('returns the body of the version section, up to the next one', () => {
    assert.equal(changelogSection(CHANGELOG, '1.2.3'), '### Added\n\n- Everything.');
    assert.equal(changelogSection(CHANGELOG, '1.2.2'), '- Older.');
  });
  test('does not match a version that only shares a prefix', () => {
    assert.equal(changelogSection('## [1.2.30]\n\n- x\n', '1.2.3'), undefined);
    assert.equal(changelogSection('## [1.2.3-rc.1]\n\n- x\n', '1.2.3'), undefined);
  });
  test('accepts headings without brackets or with a v', () => {
    assert.equal(changelogSection('## 1.2.3\n- a\n', '1.2.3'), '- a');
    assert.equal(changelogSection('## [v1.2.3] - today\n- b\n', '1.2.3'), '- b');
  });
});

describe('checkRelease', () => {
  test('accepts a tag when the versions and the changelog agree', () => {
    const result = checkRelease(fixture('ok'), 'v1.2.3');
    assert.deepEqual(result.errors, []);
    assert.equal(result.version, '1.2.3');
  });

  test('lists every version source it checked', () => {
    const { found, errors } = collectVersions(fixture('sources'));
    assert.deepEqual(errors, []);
    assert.deepEqual(
      found.map((f) => f.source),
      [
        'Cargo.toml [workspace.package]',
        'Cargo.lock (ubn-core)',
        'Cargo.lock (sources)',
        'Cargo.lock (server)',
        'web/package.json',
      ],
    );
  });

  test('refuses a tag that does not match the workspace version', () => {
    const { errors } = checkRelease(fixture('tag-mismatch'), 'v1.2.4');
    assert.ok(
      errors.some((e) => e.startsWith('Cargo.toml [workspace.package]: version is "1.2.3"')),
      errors.join('\n'),
    );
    assert.ok(errors.some((e) => e.startsWith('web/package.json')));
  });

  const mismatches = {
    'workspace Cargo.toml': {
      'Cargo.toml': `[workspace]\nmembers = ["crates/core", "crates/sources", "crates/server"]\n\n[workspace.package]\nversion = "1.2.2"\n`,
    },
    'web/package.json': { 'web/package.json': JSON.stringify({ version: '1.2.2' }) },
    'crate version': {
      'crates/server/Cargo.toml': `[package]\nname = "server"\nversion = "1.2.2"\n`,
    },
    'Cargo.lock': { 'Cargo.lock': '[[package]]\nname = "server"\nversion = "1.2.2"\n' },
  };
  for (const [what, overrides] of Object.entries(mismatches)) {
    test(`refuses a mismatched ${what}`, () => {
      const name = `mismatch-${what.replace(/\W+/g, '-')}`;
      const { errors } = checkRelease(fixture(name, '1.2.3', overrides), 'v1.2.3');
      assert.ok(errors.length > 0, 'expected an error');
      assert.ok(
        errors.some((e) => /"1\.2\.2"|no entry/.test(e)),
        errors.join('\n'),
      );
    });
  }

  test('refuses a tag without a changelog section', () => {
    const root = fixture('no-section', '1.2.4', {
      'CHANGELOG.md': CHANGELOG,
    });
    assert.deepEqual(checkRelease(root, 'v1.2.4').errors, [
      'CHANGELOG.md: no "## [1.2.4]" section',
    ]);
  });

  test('refuses a missing changelog or an empty section', () => {
    const missing = fixture('no-changelog', '1.2.3', { 'CHANGELOG.md': null });
    assert.deepEqual(checkRelease(missing, 'v1.2.3').errors, ['CHANGELOG.md: missing']);
    const empty = fixture('empty-section', '1.2.3', {
      'CHANGELOG.md': '# Changelog\n\n## [1.2.3]\n\n## [1.2.2]\n\n- Older.\n',
    });
    assert.deepEqual(checkRelease(empty, 'v1.2.3').errors, [
      'CHANGELOG.md: the "## [1.2.3]" section is empty',
    ]);
  });

  test('refuses a malformed tag', () => {
    assert.equal(checkRelease(fixture('bad-tag'), '1.2.3').errors.length, 1);
  });
});

describe('this repository', () => {
  test('declares one version everywhere', () => {
    const { found, errors } = collectVersions(repoRoot);
    assert.deepEqual(errors, []);
    const versions = new Set(found.map((f) => f.version));
    assert.equal(versions.size, 1, found.map((f) => `${f.source}: ${f.version}`).join('\n'));
  });
});

describe('command line', () => {
  const run = (args, env = {}) =>
    spawnSync(process.execPath, [script, ...args], {
      encoding: 'utf8',
      env: { ...process.env, GITHUB_REF_NAME: '', ...env },
    });

  test('exits 1 and names the problem on a mismatched tag', () => {
    const r = run(['v999.0.0']);
    assert.equal(r.status, 1);
    assert.match(r.stderr, /Release check failed for v999\.0\.0/);
    assert.match(r.stderr, /web\/package\.json: version is/);
  });

  test('exits 2 on bad usage', () => {
    assert.equal(run([]).status, 2);
    assert.equal(run(['v1.0.0', 'v1.0.1']).status, 2);
    assert.equal(run(['v1.0.0', '--unknown']).status, 2);
  });

  test('exits 0 on a good tag, read from GITHUB_REF_NAME', () => {
    const root = fixture('cli');
    const r = run(['--root', root], { GITHUB_REF_NAME: 'v1.2.3' });
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /Release check passed: v1\.2\.3 \(version 1\.2\.3\)/);
  });
});
