#!/usr/bin/env bash
# Shared version and metadata definitions sourced by storytold/craft-common-actions
# (`resolve-version`, `export-app-build-env`) and LoreCraft's packaging scripts.

export ENV_PREFIX="LORECRAFT"
export APP_NAME="lorecraft"
export APP_TITLE="LoreCraft"
export APP_BUNDLE_ID="io.github.tzhaos.lorecraft"

if [ -z "${VERSION:-}" ]; then
  VERSION="$(sed -n '/^\[workspace\.package\]/,/^\[/{s/^version *= *"\([^"]*\)".*/\1/p;}' Cargo.toml | head -n 1)"
fi
export VERSION
