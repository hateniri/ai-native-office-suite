#!/usr/bin/env python3
"""Compare the test names seen on the 115-B build against the 113 inventory."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

if not __debug__:
    sys.exit("Python assertions required")
logs, reference = map(Path, sys.argv[1:])
assert sha256(reference.read_bytes()).hexdigest() == "a484128d3b9a215ecb56835b1c98a71df3e4ef2f3f3e9e05837b9dbc961a706f"


def read(name):
    assert (logs / (name + ".rc")).read_text().strip() == "0", name
    return (logs / (name + ".log")).read_text()


def rust(name, listing=False):
    counts = Counter()
    cases = Counter()
    group = None
    for line in read(name).splitlines():
        if m := re.fullmatch(r"\s*Running (.+) \((.+?)\)", line):
            binary = re.sub(r"-[0-9a-f]{16}$", "", Path(m[2]).name)
            group = (m[1], binary)
        elif m := re.fullmatch(r"\s*Doc-tests (\S+)", line):
            group = ("Doc-tests", m[1])
        elif (m := re.fullmatch(r"(\S+): test" if listing else r"test (\S+) \.\.\. ok", line)):
            assert group
            cases[(*group, m[1])] += 1
        elif m := re.fullmatch(r"(\d+) tests?, 0 benchmarks" if listing else
                               r"test result: ok\. (\d+) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;.*", line):
            counts[group] += int(m[1])
        elif line.startswith("test result:"):
            raise ValueError(line)
    assert cases and Counter(x[:2] for x in cases.elements()) == counts
    return cases


actual = []
summary = {}


def record(suite, items):
    entries = sorted(items)
    summary[suite] = len(entries)
    for item in entries:
        actual.append([suite, *item] if isinstance(item, tuple) else [suite, item])


products = rust("product-release")
assert products == rust("product-list", listing=True)
f1 = sorted(t for t in products.elements() if t[-1].startswith("operations::formula::column_aggregate_tests::"))
assert len(set(f1)) == len(f1) == 4
record("product-release", (products - Counter(f1)).elements())
for suite in ["desktop-gui", "desktop-nogui", "collab-test"]:
    record(suite, (k[-1] for k in rust(suite).elements()))
service = read("service")
assert re.search("^OK$", service, re.M) and not re.search(r"\.\.\. (FAIL|ERROR|skipped)", service)
cases = re.findall(r"^(test_\S+) \(([^)]+)\) \.\.\.", service, re.M)
assert len(cases) == int(re.search(r"Ran (\d+) tests", service)[1])
record("service", cases)
for suite in ["browser", "schema-js", "sheet-grid", "entrance"]:
    log = read(suite)
    totals = {k:int(v) for k, v in re.findall(r"^# (tests|pass|fail|skipped|todo|cancelled) (\d+)$", log, re.M)}
    tests = re.findall(r"^ok \d+ - (.+)$", log, re.M)
    assert totals["tests"] == totals["pass"] == len(tests)
    assert all(totals[k] == 0 for k in ("fail", "skipped", "todo", "cancelled"))
    record(suite, tests)

names = "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in actual).encode()
assert len(actual) == 595
assert names == reference.read_bytes()
(logs / "test-names-115b.jsonl").write_bytes(names)
result = dict(matched=len(actual), sha256=sha256(names).hexdigest(), missing=0, renamed=0,
              failed=0, ignored=0, suites=summary, separately_counted_f1=f1)
print(json.dumps(result, indent=2, ensure_ascii=False))
