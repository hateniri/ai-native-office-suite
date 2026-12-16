// Run with node --test, playwright-core, Chrome, and a built office-web executable.
const assert = require("node:assert/strict");
const { execFileSync, spawn } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { createInterface } = require("node:readline");
const { test } = require("node:test");
const { chromium } = require("playwright-core");

const fixtures = path.resolve(__dirname, "../../../tests/fixtures");
const asset = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Y6.png";
const sheet = "01J9Z3K7Q8M2N4P6R8T0V2X4Y7";
const columnText = "段組みの内側";
const sheetCaption = "元シートの範囲";
const assetCaption = "同梱した図";
const imageLabel = "既存の画像表示名";

async function original(format) {
    if (format === "jmd") {
        const report = await fs.readFile(path.join(fixtures, "weekly-report.jmd"), "utf8");
        const header = report.slice(0, report.indexOf("\n---\n") + 5);
        return [header, "# 表題", "::: columns\n" + columnText + "\n:::",
            `{{embed:sheet=${sheet} view=range:集計!A1:D8 caption="${sheetCaption}"}}`,
            `{{embed:source=${asset} caption="${assetCaption}"}}`,
            "::: plugin.future version=2\n独自の原文\n:::", "生成時の値は12秒。",
            `{{embed:source=${asset} view=range:A1:D8 caption="${sheetCaption}"}}\n`].join("\n\n");
    }
    const deck = JSON.parse(await fs.readFile(path.join(fixtures, "proposal.jslide"), "utf8"));
    const items = deck.slides[0].blocks[0].items;
    const id = n => "01J9Z3K7Q8M2N4P6R8T0V2X4Z" + n;
    items.push(
        {id: id(1), type: "columns", attrs: {widths: [1, 2]}, children: [
            {id: id(2), type: "paragraph", content: [{t: "text", text: columnText}]}
        ], "x-original": null},
        {id: id(3), type: "embed", attrs: {source: sheet, view: "range:集計!A1:D8", caption: sheetCaption}, content: []},
        {id: id(4), type: "embed", attrs: {source: asset, caption: assetCaption}},
        {id: id(5), type: "plugin.future", content: {opaque: [null, 2]}, attrs: []},
        {id: id(6), type: "paragraph", content: [{t: "text", text: "生成時の値は12秒。"}]},
        {id: id(7), type: "embed", attrs: {source: asset, view: "range:A1:D8", caption: sheetCaption}},
        {id: id(8), type: "embed", attrs: {source: asset, "x-plugin:style": {palette: [null, 2]}}, children: []},
        {id: id(9), type: "image", attrs: {source: asset, view: imageLabel}}
    );
    return JSON.stringify(deck);
}

async function openInBrowser(t, format, input, endpoints = []) {
    const dir = await fs.mkdtemp(path.join(os.tmpdir(), "office-legacy-"));
    t.after(() => fs.rm(dir, {recursive: true, force: true}));
    const file = path.join(dir, "legacy." + format);
    await fs.writeFile(file, input);
    const server = spawn(process.env.OFFICE_WEB_BIN || "office-web", [file, "0"], {stdio: ["ignore", "pipe", "inherit"]});
    t.after(() => server.kill());
    const lines = createInterface({input: server.stdout});
    const [url] = await Promise.race([
        once(lines, "line"),
        once(server, "exit").then(([code]) => { throw Error("office-web exited with " + code); }),
    ]);
    assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/$/);
    const browser = await chromium.launch(process.env.CHROME_BIN
        ? {executablePath: process.env.CHROME_BIN} : {channel: "chrome"});
    t.after(() => browser.close());
    const page = await browser.newPage();
    const requests = [];
    page.on("request", request => requests.push(request.url()));
    await page.goto(url);
    const blocks = page.locator("#blocks");
    const save = async () => {
        const reply = page.waitForResponse(r => r.url() === url + "api/document" && r.request().method() === "POST");
        await page.locator("#save").click();
        const response = await reply;
        assert.equal(response.status(), 200, await response.text());
        await page.locator("#receipt").waitFor();
    };
    const allowed = ["", "api/document", "app.js", "history.js", "dom.js", "grid.js", "sheets.js", "slides.js", "signing.js", "templates.js", "style.css",
        "fonts.js", "fonts/NotoSansCJKjp-Regular.otf", "fonts/NotoSansCJKjp-Bold.otf",
        "fonts/NotoSerifCJKjp-Regular.otf", "fonts/NotoSerifCJKjp-Bold.otf", ...endpoints].map(p => url + p);
    t.after(() => assert.deepEqual(requests.filter(request => !allowed.includes(request)), []));
    return {file, page, url, blocks, save};
}

async function assertPlaceholder(blocks, block) {
    const placeholder = blocks.locator("details#b-" + block.id);
    assert.equal(await placeholder.locator("summary").textContent(), "原文を保持 · " + block.type);
    assert.equal(await placeholder.locator("textarea, table").count(), 0);
}

for (const format of ["jmd", "jslide"]) {
    test(format + " renders asset references and preserves retired blocks across a neighboring edit", async t => {
        const input = await original(format);
        const {file, page, url, blocks, save} = await openInBrowser(t, format, input);
        const model = async () => (await page.request.get(url + "api/document")).json();
        const items = view => format === "jmd" ? view.blocks : view.slides[0].blocks[0].items;
        const before = items(await model());
        await save();
        assert.equal(await fs.readFile(file, "utf8"), input);
        for (const mode of ["read", "edit"]) {
            await page.locator("#" + mode).click();
            const protectedBlocks = [before[1], before[2], before[4], before[6]];
            if (format === "jslide") protectedBlocks.push(before[7]);
            for (const block of protectedBlocks) {
                await assertPlaceholder(blocks, block);
            }
            const visible = await blocks.innerText();
            assert.ok(!visible.includes(columnText) && !visible.includes(sheetCaption));
            assert.ok(visible.includes(assetCaption));
            if (format === "jslide") assert.ok(visible.includes(imageLabel));
            if (mode === "read") assert.ok(visible.includes("生成時の値は12秒。"));
        }
        const field = format === "jmd" ? page.getByLabel("見出し 1", {exact: true})
            : page.getByLabel("スライド 1 のタイトル", {exact: true});
        await field.fill("編集済みの表題");
        await save();
        await page.reload();
        await blocks.getByRole("heading", {name: "編集済みの表題", exact: true}).waitFor();
        assert.deepEqual(items(await model()).slice(1), before.slice(1));
        const saved = await fs.readFile(file, "utf8");
        if (format === "jslide") {
            assert.deepEqual(JSON.parse(saved).slides[0].blocks, JSON.parse(input).slides[0].blocks);
        } else {
            assert.ok(saved.includes("::: columns\n" + columnText + "\n:::"));
            assert.ok(saved.includes("::: plugin.future version=2\n独自の原文\n:::"));
            assert.ok(saved.includes("source=" + asset) && saved.includes("sheet=" + sheet));
        }
    });
}

test("legacy JSlide embeds remain opaque when saving and editing a neighboring paragraph", async t => {
    const input = await fs.readFile(path.join(fixtures, "legacy/embeds.jslide"), "utf8");
    const {file, page, blocks, save} = await openInBrowser(t, "jslide", input);
    const embeds = JSON.parse(input).slides[0].blocks[0].items.filter(b => b.type === "embed");
    assert.equal(embeds.length, 5);
    await save();
    assert.equal(await fs.readFile(file, "utf8"), input);
    for (const mode of ["read", "edit"]) {
        await page.locator("#" + mode).click();
        for (const embed of embeds) await assertPlaceholder(blocks, embed);
    }
    await page.getByLabel("段落の本文", {exact: true}).fill("編集した段落");
    await save();
    assert.equal(await fs.readFile(file, "utf8"), input.replace("隣の段落", "編集した段落"));
    await page.reload();
    await blocks.getByText("編集した段落", {exact: true}).waitFor();
    for (const embed of embeds) await assertPlaceholder(blocks, embed);
});

test("imports the published delegation template, displays its source and removes it", async t => {
    const filename = "power-of-attorney.choba-pack";
    const id = "01KBY400000000000000000000";
    const endpoint = "api/templates";
    const input = await fs.readFile(path.join(fixtures, "weekly-report.jmd"));
    const {page, file} = await openInBrowser(t, "jmd", input, [
        endpoint, endpoint + "/packs/" + filename, endpoint + "/packs/" + id
    ]);
    await page.getByText("業種別テンプレート", {exact:true}).click();
    await page.getByText("登録されたパッケージはありません。").waitFor();
    await page.locator("#pack-file").setInputFiles(path.resolve(fixtures, "../../docs/examples", filename));
    await page.getByText("委任状を登録しました。").waitFor();
    const panel = page.locator("#pack-list");
    assert.match(await panel.textContent(), /帳場 仕様例.*Apache-2.0/);
    await panel.locator("summary").click();
    assert.match(await panel.textContent(), /記名押印（必須）/);
    assert.match(await panel.textContent(), /印影を作成・転写せず/);
    await page.getByRole("button", {name:"委任状を取り外す"}).click();
    await page.getByText("委任状を取り外しました。").waitFor();
    assert.equal(await panel.locator("section").count(), 0);
    assert.deepEqual(await fs.readFile(file), input);
});

test("shows the reason for a damaged registration and removes it by its stored ID", async t => {
    const name = "power-of-attorney.choba-pack";
    const sample = await fs.readFile(path.resolve(fixtures, "../../docs/examples", name));
    const endpoint = "api/templates";
    const id = "01KBY400000000000000000000";
    const {page, url, file} = await openInBrowser(t, "jmd", await original("jmd"), [
        endpoint, endpoint + "/packs/" + name, endpoint + "/packs/" + id
    ]);
    const uploaded = await page.request.post(url + endpoint + "/packs/" + name, {
        data: sample, headers: {"Content-Type": "application/octet-stream"}
    });
    assert.equal(uploaded.status(), 200);
    execFileSync("python3", ["-c", [
        "import sqlite3, sys",
        "with sqlite3.connect(sys.argv[1]) as db:",
        "    assert db.execute('UPDATE packs SET archive=? WHERE id=?', (b'damaged', sys.argv[2])).rowcount == 1"
    ].join("\n"), path.join(path.dirname(file), ".office-packs.sqlite3"), id]);
    await page.getByText("業種別テンプレート", {exact:true}).click();
    const section = page.locator("#pack-list section").filter({hasText: id});
    await section.getByText(/破損：.*ZIP/).waitFor();
    assert.equal(await section.locator("details").count(), 0);
    await section.getByRole("button", {name: id + "を取り外す"}).click();
    await page.getByText(id + "を取り外しました。").waitFor();
    assert.deepEqual(await (await page.request.get(url + endpoint)).json(), {packs: []});
});
