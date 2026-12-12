#!/usr/bin/env bash
set -euo pipefail

VERSION=$(grep '^version =' Cargo.toml | head -n1 | cut -d '"' -f2)
CRATE_NAME=$(grep '^name =' Cargo.toml | head -n1 | cut -d '"' -f2)
echo "Publishing version: $VERSION"

# Skip when this version is already on crates.io so re-running the workflow
# stays idempotent (only a confirmed 200 skips; any other response falls
# through to cargo publish, which fails loudly if the version really exists).
if curl -fsS -A "lightvm-publish-ci" \
  "https://crates.io/api/v1/crates/${CRATE_NAME}/${VERSION}" > /dev/null; then
  echo "${CRATE_NAME}@${VERSION} is already published on crates.io - skipping"
  exit 0
fi

cargo publish --allow-dirty --token "$TOKEN"
