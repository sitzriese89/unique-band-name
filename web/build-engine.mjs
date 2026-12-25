#!/usr/bin/env node
// Builds the logo engine, `crates/logo-wasm`, for the browser (ADR-58) and puts it where the
// logo page imports it from: src/lib/logo/engine.wasm, which is not committed.
//
//   pnpm --dir web engine
//
// `pnpm dev`, `build` and `test` run it first. With `--optional` a failure is a warning and they
// go on: without the engine only the logo page doesn't work, and its wasm test is skipped.

import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, rmSync } from 'node:fs';
import { join } from 'node:path';

const TARGET = 'wasm32-unknown-unknown';
const root = join(import.meta.dirname, '..');
const engine = join(import.meta.dirname, 'src/lib/logo/engine.wasm');

/**
 * @param {string} command
 * @param {string[]} args
 * @param {import('node:child_process').SpawnSyncOptions} [options]
 */
function run(command, args, options = {}) {
  const done = spawnSync(command, args, { cwd: root, encoding: 'utf8', ...options });
  if (done.error) {
    throw new Error(`${command} didn't start. Install Rust from https://rustup.rs.`);
  }
  if (done.status !== 0) throw new Error(`${command} ${args[0]} failed (see above).`);
  return String(done.stdout ?? '');
}

function build() {
  const libraries = run('rustc', ['--print', 'target-libdir', '--target', TARGET]).trim();
  if (!existsSync(libraries)) {
    throw new Error(
      `Rust can't build for WebAssembly yet. Add the target once: rustup target add ${TARGET} ` +
        '(Rust from a Linux distribution: its package, e.g. "rust-wasm" on Arch).',
    );
  }
  run('cargo', ['build', '-p', 'ubn-logo-wasm', '--target', TARGET, '--profile', 'wasm'], {
    stdio: 'inherit',
  });
  const metadata = run('cargo', ['metadata', '--format-version', '1', '--no-deps'], {
    maxBuffer: 64 * 1024 * 1024,
  });
  const target = JSON.parse(metadata).target_directory;
  copyFileSync(join(target, TARGET, 'wasm/ubn_logo_wasm.wasm'), engine);
}

try {
  build();
} catch (error) {
  // An engine of older code must not pass for the current one.
  rmSync(engine, { force: true });
  console.error(
    `\nThe logo engine was not built. ${error instanceof Error ? error.message : error}\n`,
  );
  if (!process.argv.includes('--optional')) process.exit(1);
  console.error('Going on without it: only the logo page needs it.\n');
}
