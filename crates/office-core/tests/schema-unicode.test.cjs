const assert = require("node:assert/strict");
const {createHash} = require("node:crypto");
const test = require("node:test");
const schema = require("../../../docs/schemas/office-file.json");
const reference = require("../../../tests/fixtures/unicode-17.0-letter-number.json");

test("published block type patterns in Unicode mode match Unicode 17.0 Letter and Number", () => {
    const block = schema.$defs.block;
    const hasPrefix = new RegExp(block.else.properties.type.pattern, "u");
    const missingName = new RegExp(block.properties.type.not.pattern, "u");
    for (const prefix of ["plugin.", "x-"]) {
        const decisions = [];
        for (let code = 0; code <= 0x10ffff; code++) {
            if (code >= 0xd800 && code <= 0xdfff) continue;
            const name = prefix + String.fromCodePoint(code);
            decisions.push(hasPrefix.test(name) && !missingName.test(name) ? 1 : 0);
        }
        const digest = createHash("sha256").update(Buffer.from(decisions)).digest("hex");
        assert.equal(digest, reference.sha256, prefix);
    }
});
