#!/usr/bin/env bash
# Run the whole benchmark from the repository root, on a machine with Docker and
# at least 8 cores. Results go to bench/results/ (gitignored) and bench/RESULTS.md.
#
#   ./bench/run.sh all      # build, seed, measure both apps, write RESULTS.md
#   ./bench/run.sh build
#   ./bench/run.sh seed
#   ./bench/run.sh php
#   ./bench/run.sh rust
#   ./bench/run.sh report
#
# Expects a checkout of the last PHP release next to this one (../php, or set
# PHP_DIR), e.g. `git worktree add ../php 432e3b6`, and k6 at ~/bin/k6 (or set
# K6). Builds, apps and MySQL run in Docker; k6 runs on the host, pinned to
# cores 4-7.
set -euo pipefail
cd "$(dirname "$0")/.."

phase="${1:-all}"

case "$phase" in
    all)
        python3 bench/bench.py build
        python3 bench/bench.py seed
        python3 bench/bench.py measure --app php
        python3 bench/bench.py measure --app rust
        python3 bench/bench.py report
        ;;
    build | seed | php | rust | report)
        if [[ "$phase" == "php" || "$phase" == "rust" ]]; then
            python3 bench/bench.py measure --app "$phase"
        else
            python3 bench/bench.py "$phase"
        fi
        ;;
    *)
        echo "unknown phase: $phase" >&2
        exit 2
        ;;
esac
