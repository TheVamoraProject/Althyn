#!/bin/sh
# Rebuilds packages/edgeon/ from the built-in scene and packs dist/edgeon.awp
# (the built-in "edgeon" wallpaper and the package share one scene file).
set -e
cd "$(dirname "$0")/.."
cp src/qml/EdgeonScene.qml packages/edgeon/scene.qml
mkdir -p dist
althyn-wp pack packages/edgeon dist/edgeon.awp
