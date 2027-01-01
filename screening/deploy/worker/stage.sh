#!/bin/sh
# Run from a clean staging directory so only reviewed static files are uploaded.
set -eu
umask 077
cd "$(dirname "$0")/../../.."
worker=screening/deploy/worker
stage=$(mktemp -d "$worker/.stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cp "$worker"/sunrise.png "$worker"/public/index.html "$worker"/public/_headers "$stage/"
cargo run --locked --release --example worker_streams -- "$stage/streams"
STREAMS="$stage/streams" node --test "$worker/gate.test.mjs" "$worker/stream.test.mjs"
test ! -L "$worker/.dist"
rm -rf "$worker/.dist"
mv "$stage" "$worker/.dist"
