#!/usr/bin/env bash
set -euo pipefail
export LIBGL_ALWAYS_SOFTWARE=1
runtime/target/release/zakuro --renderer gl --mute &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for i in {1..30}; do
    kill -0 "$pid"
    sleep 1
    if import -silent -window root launcher.png; then
        colors=$(identify -format "%k" launcher.png)
        if (( colors > 50 )); then exit 0; fi
    fi
done
echo "Launcher did not draw on the virtual display" >&2
exit 1
