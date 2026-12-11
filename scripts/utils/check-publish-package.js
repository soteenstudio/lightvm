/**
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 */

/**
 * `prepublishOnly` guard: refuses to publish a dirty package manifest.
 *
 * The local build workflow (scripts/build/build-npm.js and
 * scripts/build/build-binary.js) temporarily rewrites package.json to
 * `lightvm-test` and pushes `binaries` into "files" so the local tarball ships
 * the native binary. If that mutation is ever left behind (interrupted build,
 * committed by accident), the production `lightvm` package would publish the
 * whole `binaries/` folder to npm. This script fails the publish instead.
 *
 * Note: `pnpm pack` does NOT run this script, so local `lightvm-test` packs
 * keep working; only `pnpm publish` is guarded.
 */

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PKG_PATH = path.resolve(__dirname, '..', '..', 'package.json');
const EXPECTED_NAME = 'lightvm';

const pkg = JSON.parse(fs.readFileSync(PKG_PATH, 'utf-8'));
const problems = [];

if (pkg.name !== EXPECTED_NAME) {
  problems.push(
    `package name is "${pkg.name}" but must be "${EXPECTED_NAME}" — package.json is still in the local "lightvm-test" mode`,
  );
}

const files = Array.isArray(pkg.files) ? pkg.files : [];
for (const entry of files) {
  const normalized = String(entry).replace(/^\.\//, '').replace(/\/+$/, '');
  if (normalized === 'binaries' || normalized.startsWith('binaries/')) {
    problems.push(
      `"files" contains "${entry}" — the local binaries/ folder must never be published in the main package`,
    );
  }
}

if (problems.length > 0) {
  console.error(
    '\n𐄂 Refusing to publish: package.json is not in a publishable state.',
  );
  for (const problem of problems) {
    console.error(`  - ${problem}`);
  }
  console.error(
    '\n  Restore it first: git checkout -- package.json\n  Then rebuild and publish again.\n',
  );
  process.exit(1);
}

console.log(
  '✔ package.json is clean: main package will not include binaries/.',
);
