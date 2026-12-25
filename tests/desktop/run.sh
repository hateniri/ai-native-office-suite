#!/usr/bin/env bash
# Run on an isolated X display and session bus. The inherited network namespace is preserved.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
if [[ ${JK_TEST_DISPLAY:-} != 1 ]]; then
    work=$(mktemp -d)
    Xvfb -displayfd 3 -screen 0 1700x1000x24 -nolisten tcp 3>"$work/display" >"$work/Xvfb.log" 2>&1 &
    xpid=$!
    trap 'kill "$xpid" 2>/dev/null || true; rm -rf "$work"' EXIT
    for i in {1..100}; do [[ -s "$work/display" ]] && break; sleep .1; done
    export DISPLAY=":$(cat "$work/display")" JK_TEST_DISPLAY=1
    dbus-run-session -- bash "$0" "$@"
    exit
fi
# GTK exposes the native menus and confirmation buttons on the accessibility bus.
gdbus call --session --timeout 10 --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.a11y.Bus.GetAddress >/dev/null
openbox > /dev/null 2>&1 &
wm=$!
trap 'kill "$wm" 2>/dev/null || true' EXIT
if [[ -n ${JK_CONNECT_TRACE:-} ]]; then
    strace -f -s 240 -e trace=connect -o "$JK_CONNECT_TRACE" /usr/bin/python3 -B "$root/tests/desktop/check.py" "$@"
    # Run after the regular E2E, on the same extracted deb without strace overhead.
    /usr/bin/python3 -B "$root/stress/b115_stage2/desktop.py" "$@"
else
    /usr/bin/python3 -B "$root/tests/desktop/check.py" "$@"
fi
