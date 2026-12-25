#!/bin/sh
# 第115-A 第1段階は台帳と生成器の照合だけを実行する。
set -eu
cd "$(dirname "$0")"
export CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=1
export PATH="$PWD/../target/batch115a/tools/bin:$PATH"
version=$(cargo nextest --version | awk 'NR == 1 {print $2}')
if [ "$version" != 0.9.131 ]; then
    echo "cargo-nextest 0.9.131 required (found $version)" >&2
    exit 1
fi
# The operator checks the five-minute gate before starting. Always show
# the readings bracketing this run, even if nextest fails.
load_sample() {
    printf '%s %s=%s\n' "$(date -u +%FT%TZ)" "$1" "$(cut -d' ' -f1 /proc/loadavg)"
}
load_sample load1_before
trap 'load_sample load1_after' EXIT
cargo nextest run --locked --cargo-profile release --profile stress \
    -p stress-gen --features stress --test catalog \
    --retries=0 --flaky-result fail --test-threads=1 --stress-count 1
