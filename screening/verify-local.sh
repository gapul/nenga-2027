#!/bin/sh
# No deployment, external notifications, live credentials or public listeners.
# Run cargo fetch --locked before taking the build offline.
set -eu
cd "$(dirname "$0")"
case "${1:-}" in ""|--playback|--release) ;; *) echo "Unknown verification mode" >&2; exit 2 ;; esac
[ "$#" -le 1 ] || exit 2
export CARGO_NET_OFFLINE=true
(
    cd ..
    cargo fmt --all --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked --all-targets
    cargo build --locked --bin nenga
)
python3 -B test_preflight.py
python3 -B deploy/test-lifecycle.py
sh deploy/test-signing.sh
if [ "${1:-}" = "--playback" ] || [ "${1:-}" = "--release" ]; then
    python3 -B smoke.py
    python3 -B web_smoke.py
    if [ "$(uname -s)" = Linux ]; then
        python3 -B qa/activated.py "$(python3 -B -c 'from qa.binary import build_player; print(build_player())')"
    fi
fi
if [ "${1:-}" = "--release" ]; then
    python3 -B preflight.py
fi
