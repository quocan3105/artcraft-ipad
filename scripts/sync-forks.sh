#!/usr/bin/env bash
# Clone or update all 4 ArtCraft forks on branch ipad-2020 inside forks/
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FORKS_DIR="$ROOT/forks"
mkdir -p "$FORKS_DIR"

REPOS=(photocraft vectorcraft lightcraft cadcraft)

for name in "${REPOS[@]}"; do
  dir="$FORKS_DIR/$name"
  url="https://github.com/quocan3105/${name}.git"
  if [[ -d "$dir/.git" ]]; then
    echo "==> Updating $name (ipad-2020)..."
    git -C "$dir" fetch origin ipad-2020 --depth=50 || true
    git -C "$dir" checkout ipad-2020 || git -C "$dir" checkout -b ipad-2020 origin/ipad-2020
    git -C "$dir" pull --ff-only origin ipad-2020 || echo "  (local changes present in $name; skipped ff pull)"
  else
    echo "==> Cloning $name (ipad-2020)..."
    git clone --depth 50 --branch ipad-2020 "$url" "$dir"
  fi
done

echo "==> All 4 forks synced in $FORKS_DIR"
