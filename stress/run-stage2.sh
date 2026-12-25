#!/usr/bin/env bash
# Run after two load1 samples < 16 taken five minutes apart (see README).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$PWD/target/batch115a/tools/bin:$PATH"
version=$(cargo nextest --version | awk 'NR == 1 {print $2}')
if [[ "$version" != 0.9.131 ]]; then
    echo "cargo-nextest 0.9.131 required (found $version)" >&2
    exit 1
fi
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} RUST_TEST_THREADS=1
[[ "$CARGO_BUILD_JOBS" =~ ^[1-4]$ ]] || exit 2
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$PWD/target/batch115a/build"}
dest=${OFFICE_STRESS_DIR:-"$PWD/target/batch115a/stage2"}
mkdir -p "$dest" "$CARGO_TARGET_DIR"
dest=$(realpath "$dest")
CARGO_TARGET_DIR=$(realpath "$CARGO_TARGET_DIR")
export OFFICE_STRESS_LOG="$dest/measurements.jsonl" OFFICE_STRESS_LEDGER="$dest/ledger.json"
export OFFICE_STRESS_GEN="$CARGO_TARGET_DIR/release/stress-gen"
export OFFICE_STRESS_COMMIT
OFFICE_STRESS_COMMIT=$(git rev-parse HEAD)
unset OFFICE_STRESS_CHILD
if [[ -e "$OFFICE_STRESS_LOG" ]]; then
    echo "Use an empty OFFICE_STRESS_DIR to preserve previous measurements" >&2
    exit 2
fi

load_sample() {
    printf '%s %s=%s\n' "$(date -u +%FT%TZ)" "$1" "$(cut -d' ' -f1 /proc/loadavg)"
}
while ! awk '{exit !($1 < 16)}' /proc/loadavg; do sleep 5; done
load_sample load1_before
trap 'load_sample load1_after' EXIT
python3 -B stress/office/ledger.py "$OFFICE_STRESS_LEDGER"
cargo build --locked --release --manifest-path stress/Cargo.toml -p stress-gen
metadata=()
if [[ -n ${OFFICE_STRESS_METADATA:-} ]]; then
    metadata=(--cargo-metadata "$OFFICE_STRESS_METADATA")
fi
test_tmp=$(mktemp -d /tmp/office-115a.XXXXXXXX)
export TMPDIR="$test_tmp"
echo "commit=$OFFICE_STRESS_COMMIT tmp=$TMPDIR"
cargo nextest run --locked --config-file stress/.config/nextest.toml --profile stress \
    "${metadata[@]}" -p office-mcp --bin office-mcp --features stress-hooks \
    --retries=0 --flaky-result fail --test-threads=1 --stress-count 1 \
    --no-fail-fast -E 'test(/^stress::/) - test(/^stress::b[012]::/)'
rmdir "$test_tmp"
python3 -B stress/office/verify.py "$dest" "$OFFICE_STRESS_COMMIT"
