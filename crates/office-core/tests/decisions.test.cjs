const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");
const test = require("node:test");

test("published decision headings are consecutive from D-001 through at least D-041", () => {
    const ledger = readFileSync(require.resolve("../../../docs/DECISIONS.md"), "utf8");
    const ids = Array.from(ledger.matchAll(/^## (D-\S+)/gm), match => match[1]);

    for (const [index, id] of ids.entries()) {
        const expected = "D-" + String(index + 1).padStart(3, "0");
        assert.equal(id, expected, `expected ${expected} at decision heading ${index + 1}, found ${id}`);
    }
    assert.ok(ids.length >= 41, "the published ledger must include D-041");
});
