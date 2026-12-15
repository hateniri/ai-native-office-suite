// Run like sheet-grid.cjs. PDF export also needs office-pdf beside office-web.
const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { createInterface } = require("node:readline");
const { test } = require("node:test");
const { chromium } = require("playwright-core");

const samples = {document: "週次報告サンプル.jmd", sheet: "見積書サンプル.jsheet", slides: "提案スライドサンプル.jslide", contract: "業務委託契約書サンプル.jmd"};

async function open(t, viewport = {width: 1280, height: 860}) {
    const dir = await fs.mkdtemp(path.join(os.tmpdir(), "office-folder-"));
    t.after(() => fs.rm(dir, {recursive: true, force: true}));
    const server = spawn(process.env.OFFICE_WEB_BIN || "office-web", ["--folder", dir, "0"], {stdio: ["ignore", "pipe", "inherit"]});
    t.after(() => server.kill());
    const [url] = await Promise.race([
        once(createInterface({input: server.stdout}), "line"),
        once(server, "exit").then(([code]) => { throw Error("office-web exited with " + code); }),
    ]);
    // Chrome replaces Japanese download names when the locale is not UTF-8.
    const browser = await chromium.launch({env: {...process.env, LC_ALL: "C.UTF-8"},
        ...(process.env.CHROME_BIN ? {executablePath: process.env.CHROME_BIN} : {channel: "chrome"})});
    t.after(() => browser.close());
    const page = await browser.newPage({viewport});
    const problems = [];
    page.on("pageerror", e => problems.push(String(e)));
    page.on("console", m => { if (m.type() === "error" && !page.expectErrors) problems.push(m.text()); });
    t.after(() => assert.deepEqual(problems, []));
    // Every question is recorded; `answer` decides the next ones.
    page.asked = [];
    page.answer = true;
    page.on("dialog", d => { page.asked.push(d.message()); return page.answer ? d.accept() : d.dismiss(); });
    await page.goto(url);
    await page.locator(".files a").nth(3).waitFor();
    return {
        page, dir, url,
        enter: async tool => {
            await page.goto(url);
            await page.locator(`[data-tool="${tool}"] .files a`).first().click();
            await page.locator("#status", {hasText: "保存済み"}).waitFor();
            assert.equal(await page.locator("body").getAttribute("data-tool"), tool);
        },
        save: async () => { await page.locator("#save").click(); await page.locator("#receipt").waitFor(); },
        read: name => fs.readFile(path.join(dir, name), "utf8"),
    };
}
const button = (page, name) => page.getByRole("button", {name, exact: true});

test("the entrance names four tools and every sample can be edited, saved and opened again", async t => {
    const s = await open(t), {page} = s;
    assert.deepEqual(await page.locator(".tool h2").allTextContents(), ["JK文章", "JK表計算", "JKプレゼン", "JK契約書"]);
    for (const [tool, name] of Object.entries(samples))
        assert.equal(await page.locator(`[data-tool="${tool}"] .file-detail span`).textContent(), name);
    const text = {
        document: ["次回の報告は12月18日（金）です。", "次回の報告は12月25日（金）13:30、場所は[2F]です。"],
        slides: ["紙の点検表を、事務所で打ち直している", "紙の点検表を、翌朝に打ち直している"],
        contract: ["代表取締役　青葉 実　㊞", "代表取締役　青葉 茂　㊞"],
    };
    for (const [tool, [before, after]] of Object.entries(text)) {
        await s.enter(tool);
        await page.locator("#edit").click();
        const index = await page.locator("#blocks textarea").evaluateAll((all, value) => all.findIndex(f => f.value === value), before);
        assert.notEqual(index, -1, tool);
        await page.locator("#blocks textarea").nth(index).fill(after);
        await s.save();
        await page.locator("#home").click();
        await page.locator(`[data-tool="${tool}"] .files a`).first().click();
        await page.locator("#blocks", {hasText: after.replace("㊞", "").trim()}).waitFor();
        assert.ok(!(await page.locator("#blocks").innerText()).includes(before));
        await page.locator("#edit").click();
        assert.equal(await page.locator("#blocks textarea").nth(index).inputValue(), after, "one field holds the whole text");
    }
    await s.enter("sheet");
    await page.locator('.grid tr[data-row="1"] td[data-column="1"]').click();
    await page.keyboard.type("5");
    await page.keyboard.press("Enter");
    await page.locator(".figures", {hasText: "¥895,702"}).waitFor();
    await s.save();
    await s.enter("sheet");
    await page.locator(".figures", {hasText: "¥895,702"}).waitFor();
    assert.deepEqual(page.asked, []);
});

test("new documents and copies get their own names, and a taken name is explained", async t => {
    const s = await open(t), {page} = s;
    for (const [tool, label, name, file] of [
        ["document", "新しい文章を作る", "議事録", "議事録.jmd"], ["sheet", "新しい表を作る", "12月の見積", "12月の見積.jsheet"],
        ["slides", "新しいスライドを作る", "社内説明", "社内説明.jslide"], ["contract", "新しい契約書を作る", "保守契約書", "保守契約書.jmd"]]) {
        await page.goto(s.url);
        await button(page, label).click();
        await page.locator("#create-name").fill(name);
        await button(page, "作って開く").click();
        await page.locator("#title", {hasText: name}).waitFor();
        assert.equal(await page.locator("#filename").textContent(), file);
        await page.goto(s.url);
        await page.locator(`[data-tool="${tool}"] .files a`).nth(1).waitFor();
        assert.equal(await page.locator(`[data-tool="${tool}"] .file-title`).first().textContent(), name);
    }
    page.expectErrors = true;
    await button(page, "新しい文章を作る").click();
    await page.locator("#create-name").fill("議事録");
    await page.keyboard.press("Enter");
    await page.locator(".dialog-error", {hasText: "既にあります"}).waitFor();
    await page.locator("#create-name").fill("議事録/12月");
    await page.keyboard.press("Enter");
    await page.locator(".dialog-error", {hasText: "使えません"}).waitFor();
    await page.keyboard.press("Escape");
    page.expectErrors = false;

    await s.enter("sheet");
    const name = await page.locator("#filename").textContent(), original = await s.read(name);
    await page.locator('.grid tr[data-row="1"] td[data-column="1"]').click();
    await page.keyboard.type("5");
    await page.locator("#file-menu summary").click();
    await button(page, "別名で保存…").click();
    await page.locator("#copy-name").fill("見積の写し");
    await button(page, "保存して開く").click();
    await page.locator("#filename", {hasText: "見積の写し.jsheet"}).waitFor();
    await page.locator(".figures", {hasText: "¥895,702"}).waitFor();
    assert.equal(await s.read(name), original);
    assert.deepEqual(page.asked, []);
});

test("leaving with unsaved input asks first, and PDF export saves it and downloads the file", async t => {
    const s = await open(t), {page} = s;
    await s.enter("document");
    await page.locator('.callout[data-kind="decision"] .block-label', {hasText: "決定事項"}).waitFor();
    await page.locator("#edit").click();
    await page.locator("#blocks textarea").first().fill("書きかけの見出し");
    assert.equal(await page.locator("#status").getAttribute("data-state"), "dirty");
    page.answer = false;
    await page.locator("#home").click();
    assert.match(page.asked.at(-1), /破棄して一覧へ/);
    assert.equal(await page.locator("#blocks textarea").first().inputValue(), "書きかけの見出し");
    page.answer = true;
    let pendingState;
    await page.route("**/api/document", async route => {
        pendingState = await page.locator("#status").getAttribute("data-state");
        await route.continue();
    }, {times: 1});
    const waiting = page.waitForEvent("download");
    await page.locator("#file-menu summary").click();
    await button(page, "PDFを書き出す").click();
    const download = await waiting;
    assert.match(page.asked.at(-1), /保存してから PDF/);
    assert.equal(download.suggestedFilename(), "週次報告サンプル.pdf");
    assert.equal((await fs.readFile(await download.path())).subarray(0, 5).toString(), "%PDF-");
    assert.ok((await s.read(samples.document)).includes("書きかけの見出し"));
    assert.equal(pendingState, "dirty", "the change remains unsaved while its save request is pending");
    assert.equal(await page.locator("#status").getAttribute("data-state"), null);
    const count = page.asked.length;
    await page.locator("#home").click();
    await page.locator(".tool").first().waitFor();
    assert.equal(page.asked.length, count, "a saved document closes without a question");
});

test("the contract shows its seal places and takes each signer in the chosen order", async t => {
    const s = await open(t), {page} = s;
    await s.enter("contract");
    assert.deepEqual(await page.locator(".party h3").allTextContents(), ["甲（委託者）", "乙（受託者）"]);
    assert.equal(await page.locator(".seal-place").count(), 2);
    await page.locator("#sign").click();
    await page.locator(".limits", {hasText: "法的な電子署名は行いません"}).waitFor();
    const names = () => page.locator(".steps input").evaluateAll(all => all.map(i => i.value));
    assert.deepEqual(await names(), ["緑川 葉子", "青葉 実"]);
    await button(page, "乙（受託者） を先にする").click();
    assert.deepEqual(await names(), ["青葉 実", "緑川 葉子"]);
    await button(page, "この順番で署名を始める").click();
    assert.match(await page.locator("#party-1[data-next]").innerText(), /次はここに/);
    await button(page, "青葉 実 として記名押印する").click();
    assert.equal(await page.locator(".seal").count(), 0, "agreement is required");
    await page.getByLabel("契約書の内容を確認し、合意します").check();
    await button(page, "青葉 実 として記名押印する").click();
    await page.locator("#party-1 .seal", {hasText: "青葉"}).waitFor();
    assert.equal(await page.locator("#party-0 .seal").count(), 0);
    assert.deepEqual(await page.locator('.steps [data-state="done"] strong').allTextContents(), ["青葉 実"]);
    await page.reload();
    await page.locator("#party-1 .seal").waitFor();
    await page.locator("#sign").click();
    await page.getByLabel("契約書の内容を確認し、合意します").check();
    await button(page, "緑川 葉子 として記名押印する").click();
    await page.locator("#signing h2", {hasText: "全員の記名押印がそろいました"}).waitFor();
    assert.equal(await page.locator(".seal").count(), 2);

    await page.locator("#edit").click();
    await page.locator("#blocks textarea").first().fill("前文を書き換えました。");
    await page.locator("#sign").click();
    await s.save();
    await page.locator("#signing h2", {hasText: "契約書が変わりました"}).waitFor();
    assert.equal(await page.locator(".seal").count(), 0);
    assert.equal(await page.locator('.steps [data-state="done"], .steps [aria-current]').count(), 0);
    await button(page, "最初からやり直す").click();
    await button(page, "この順番で署名を始める").waitFor();
    for (const tool of ["document", "sheet", "slides"]) {
        await s.enter(tool);
        assert.equal(await page.locator("#sign").isVisible(), false);
    }
});

test("every screen fits a phone without sideways scrolling", async t => {
    const s = await open(t, {width: 390, height: 780}), {page} = s;
    const fits = async () => assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 390, page.url());
    await fits();
    for (const tool of Object.keys(samples)) {
        await s.enter(tool);
        await fits();
    }
    await page.locator("#sign").click();
    await fits();
    await page.locator("#edit").click();
    await page.locator("#blocks textarea").first().fill("変更");
    await page.locator("#status", {hasText: "未保存の変更あり"}).waitFor();
    await fits();
});
