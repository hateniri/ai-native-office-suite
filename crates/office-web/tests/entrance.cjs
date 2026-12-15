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

async function open(t, viewport = {width: 1280, height: 860}, copySamples = false) {
    const dir = await fs.mkdtemp(path.join(os.tmpdir(), "office-folder-"));
    let server, browser;
    t.after(async () => {
        try {
            if (browser) await browser.close();
        } finally {
            if (server?.pid && server.exitCode === null && server.signalCode === null) {
                const closed = once(server, "close");
                server.kill();
                await closed;
            }
            await fs.rm(dir, {recursive: true, force: true});
        }
    });
    if (copySamples) {
        const sources = ["report.jmd", "estimate.jsheet", "proposal.jslide", "contract.jmd"];
        for (const [i, file] of Object.values(samples).entries())
            await fs.copyFile(path.join(__dirname, "../samples", sources[i]), path.join(dir, file));
    }
    server = spawn(process.env.OFFICE_WEB_BIN || "office-web", ["--folder", dir, "0"], {stdio: ["ignore", "pipe", "inherit"]});
    const [url] = await Promise.race([
        once(createInterface({input: server.stdout}), "line"),
        once(server, "exit").then(([code]) => { throw Error("office-web exited with " + code); }),
    ]);
    // Chrome replaces Japanese download names when the locale is not UTF-8.
    browser = await chromium.launch({env: {...process.env, LC_ALL: "C.UTF-8"},
        ...(process.env.CHROME_BIN ? {executablePath: process.env.CHROME_BIN} : {channel: "chrome"})});
    const context = await browser.newContext({viewport});
    const page = await context.newPage();
    const problems = [];
    page.on("pageerror", e => problems.push(String(e)));
    page.on("console", m => {
        if (m.type() === "error" && !page.expectErrors) problems.push(m.location().url + " " + m.text());
    });
    if (copySamples) page.on("response", async response => {
        if (response.status() >= 500)
            console.error(response.request().method(), new URL(response.url()).pathname, response.status(), await response.text().catch(() => ""));
    });
    t.after(() => assert.deepEqual(problems, []));
    // Every question is recorded; `answer` decides the next ones.
    page.asked = [];
    page.answer = true;
    page.on("dialog", d => { page.asked.push(d.message()); return page.answer ? d.accept() : d.dismiss(); });
    await page.goto(url);
    await page.locator(".files a").nth(3).waitFor();
    assert.equal(await page.title(), "文書の一覧 ｜ 文書エディター");
    assert.equal(await page.locator(".identity").innerText(), "文書エディター");
    return {
        page, dir, url,
        enter: async tool => {
            await page.goto(url);
            await page.locator(`[data-tool="${tool}"] .files a`).first().click();
            await page.locator("#status", {hasText: "保存済み"}).waitFor();
            assert.equal(await page.locator("body").getAttribute("data-tool"), tool);
            assert.equal(await page.title(), await page.locator("#title").textContent() + " ｜ " + await page.locator("#tool-name").textContent());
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
        if (tool === "slides") await button(page, "次へ").click();
        await page.locator("#edit").click();
        const index = await page.locator("#blocks textarea").evaluateAll((all, value) => all.findIndex(f => f.value === value), before);
        assert.notEqual(index, -1, tool);
        await page.locator("#blocks textarea").nth(index).fill(after);
        await s.save();
        await page.locator("#home").click();
        await page.locator(`[data-tool="${tool}"] .files a`).first().click();
        if (tool === "slides") await button(page, "次へ").click();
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
    await button(page, "別名で保存する").click();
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

const reloadMessage = "この契約書は他の画面で更新されています。最新の本文を読み直してから署名してください。";
const dirtyMessage = "本文を変更中です。保存すると、記名押印済みの1人分が無効になります。";
const saveMessage = "保存すると、記名押印済みの1人分が無効になり、署名は最初からやり直しになります。";
const startName = "この順番で署名を始める";
const resetName = "最初からやり直す";
const agreeName = "契約書の内容を確認し、合意します";

async function startSigning(page) {
    await page.locator("#sign").click();
    await page.getByLabel("甲（委託者） の署名者の氏名").fill("緑川 葉子");
    await page.getByLabel("乙（受託者） の署名者の氏名").fill("青葉 実");
    await button(page, startName).click();
    await page.locator(".sign-form").waitFor();
}
async function firstSeal(page) {
    await page.getByLabel(agreeName).check();
    await button(page, "緑川 葉子 として記名押印する").click();
    await page.locator("#party-0 .seal").waitFor();
}
async function contractBytes(s) {
    const file = samples.contract;
    return {
        document: await fs.readFile(path.join(s.dir, file)),
        record: await fs.readFile(path.join(s.dir, ".signing", file + ".json")),
    };
}
async function editFee(page, amount) {
    await page.locator("#edit").click();
    const fields = page.locator("#blocks textarea");
    const i = await fields.evaluateAll(all => all.findIndex(f => f.value.startsWith("委託料は、年額600,000円")));
    assert.notEqual(i, -1);
    const field = fields.nth(i);
    const original = await field.inputValue();
    await field.fill(original.replace("600,000", amount));
    return {field, original};
}
async function saveOtherFee(page) {
    const other = await page.context().newPage();
    try {
        await other.goto(page.url());
        await editFee(other, "650,000");
        await other.locator("#save").click();
        await other.locator("#receipt").waitFor();
    } finally { await other.close(); }
}

test("a refreshed signing state cannot restart a contract until the displayed body is reloaded", async t => {
    const s = await open(t), {page} = s;
    await s.enter("contract");
    await startSigning(page);
    await saveOtherFee(page);
    const saved = await contractBytes(s);
    await page.locator("#read").click();
    await page.locator("#sign").click();
    await page.getByText(reloadMessage, {exact:true}).waitFor();
    assert.match(await page.locator("#blocks").innerText(), /600,000円/);
    await button(page, resetName).click();
    await button(page, "乙（受託者） を先にする").click();
    assert.equal(await button(page, startName).isDisabled(), true);
    assert.equal(await page.locator(".sign-form button:enabled").count(), 0);
    assert.deepEqual(await contractBytes(s), saved);

    // Discarding a draft must be a separate decision from refreshing the signing state.
    const {field} = await editFee(page, "610,000");
    page.answer = false;
    await button(page, "読み直す").click();
    assert.match(page.asked.at(-1), /破棄して本文を読み直し/);
    assert.match(await field.inputValue(), /610,000円/);
    assert.deepEqual(await contractBytes(s), saved);
    page.answer = true;
    await button(page, "読み直す").click();
    await page.locator("#blocks", {hasText:"650,000円"}).waitFor();
    await page.locator("#sign").click();
    await button(page, resetName).click();
    await startSigning(page);
    await firstSeal(page);
    assert.deepEqual((await contractBytes(s)).document, saved.document);
});

test("an in-flight seal on an older body returns 409 and leaves both files untouched", async t => {
    const s = await open(t), {page} = s;
    await s.enter("contract");
    const displayed = await page.evaluate(async () => (await (await fetch("api/document")).json()).content_hash);
    await startSigning(page);
    await page.getByLabel(agreeName).check();
    let saved, sentHash;
    await page.route("**/api/signing", async route => {
        if (route.request().method() === "POST" && route.request().postDataJSON().action === "sign") {
            sentHash = route.request().postDataJSON().content_hash;
            await saveOtherFee(page);
            saved = await contractBytes(s);
        }
        await route.continue();
    });
    page.expectErrors = true;
    const response = page.waitForResponse(r => r.url().endsWith("/api/signing") && r.request().method() === "POST");
    await button(page, "緑川 葉子 として記名押印する").click();
    assert.equal((await response).status(), 409);
    assert.equal(sentHash, displayed);
    await page.getByText(reloadMessage, {exact:true}).waitFor();
    assert.equal(await page.locator(".sign-form button:enabled").count(), 0);
    assert.deepEqual(await contractBytes(s), saved);
});

test("one unsaved character hides a recorded seal and blocks signing in every view", async t => {
    const s = await open(t), {page} = s;
    await s.enter("contract");
    await startSigning(page);
    await firstSeal(page);
    const before = await contractBytes(s);
    const {field, original} = await editFee(page, "600,001");
    await page.getByText(dirtyMessage, {exact:true}).waitFor();
    assert.equal(await field.evaluate(f => document.activeElement === f), true);
    for (const mode of ["read", "sign"]) {
        await page.locator("#" + mode).click();
        await page.getByText(dirtyMessage, {exact:true}).waitFor();
        assert.equal(await page.locator(".party .seal").count(), 0);
    }
    assert.equal(await button(page, "青葉 実 として記名押印する").isDisabled(), true);
    assert.equal(await page.locator("#signing .primary:visible:enabled").count(), 0);
    assert.match(await page.locator("#status").innerText(), /未保存/);
    assert.deepEqual(await contractBytes(s), before);

    await page.locator("#edit").click();
    await field.fill(original);
    await page.locator("#read").click();
    await page.locator("#party-0 .seal").waitFor();
    assert.deepEqual(await contractBytes(s), before);
    await page.locator("#sign").click();
    await button(page, resetName).click();
    await button(page, startName).waitFor();
    await editFee(page, "600,001");
    await page.locator("#sign").click();
    assert.equal(await button(page, startName).isDisabled(), true);
});

test("saving a sealed contract asks for consent and cancellation keeps the draft and record", async t => {
    const s = await open(t), {page} = s;
    await s.enter("contract");
    await startSigning(page);
    await firstSeal(page);
    const before = await contractBytes(s);
    await s.save();
    assert.deepEqual(await contractBytes(s), before);
    assert.deepEqual(page.asked, []);

    const {field} = await editFee(page, "640,000");
    page.answer = false;
    await page.keyboard.press("Control+s");
    await page.waitForFunction(() => !document.querySelector("#save").disabled);
    assert.equal(page.asked.at(-1), saveMessage);
    assert.match(await field.inputValue(), /640,000円/);
    assert.deepEqual(await contractBytes(s), before);
    const other = await page.context().newPage();
    await other.goto(page.url());
    await other.locator("#party-0 .seal").waitFor();
    await other.close();

    page.answer = true;
    await s.save();
    assert.deepEqual(page.asked, [saveMessage, saveMessage]);
    await page.locator("#sign").click();
    await page.locator("#signing h2", {hasText:"契約書が変わりました"}).waitFor();
    assert.equal(await page.locator(".party .seal").count(), 0);
    assert.equal(await button(page, resetName).isEnabled(), true);
    const after = await contractBytes(s);
    assert.match(after.document.toString("utf8"), /640,000円/);
    assert.deepEqual(after.record, before.record);
});

test("a second seal recorded during save confirmation asks again with the new count", async t => {
    const s = await open(t), {page} = s;
    await s.enter("contract");
    await startSigning(page);
    await firstSeal(page);
    const other = await page.context().newPage();
    await other.goto(page.url());
    await other.locator("#sign").click();
    await other.getByLabel(agreeName).check();
    await editFee(page, "640,000");
    const before = await contractBytes(s);
    page.removeAllListeners("dialog");
    const first = page.waitForEvent("dialog");
    const save = page.locator("#save").click();
    const question = await first;
    assert.equal(question.message(), saveMessage);
    await button(other, "青葉 実 として記名押印する").click();
    await other.locator("#party-1 .seal").waitFor();
    const both = await contractBytes(s);
    assert.notDeepEqual(both.record, before.record);
    const second = page.waitForEvent("dialog");
    await question.accept();
    const updated = await second;
    assert.equal(updated.message(), saveMessage.replace("1人分", "2人分"));
    await updated.dismiss();
    await save;
    await page.waitForFunction(() => !document.querySelector("#save").disabled);
    assert.deepEqual(await contractBytes(s), both);
    assert.deepEqual(both.document, before.document);
    await other.close();
});

for (const initial of [1, 0]) {
    test(`a seal recorded after the save check reports ${initial + 1} invalidated signers beside the receipt`, async t => {
        const s = await open(t), {page} = s;
        await s.enter("contract");
        await startSigning(page);
        if (initial) await firstSeal(page);
        const other = await page.context().newPage();
        await other.goto(page.url());
        await other.locator("#sign").click();
        await other.getByLabel(agreeName).check();
        const oldHash = await other.evaluate(async () => (await (await fetch("api/document")).json()).content_hash);
        let justSigned;
        await page.route("**/api/document", async route => {
            assert.equal(route.request().method(), "POST");
            const signer = initial ? "青葉 実" : "緑川 葉子";
            await button(other, signer + " として記名押印する").click();
            await other.locator("#party-" + initial + " .seal").waitFor();
            justSigned = await contractBytes(s);
            await route.continue();
        }, {times:1});
        await editFee(page, "650,001");
        await s.save();
        const notice = page.locator("#receipt #signing-save-notice");
        const count = initial + 1;
        await notice.waitFor();
        assert.equal(await notice.textContent(), "保存の処理中に別の画面で記名押印がありました。記名押印済みの" + count
            + "人分が無効になり、署名は最初からやり直しになります。");
        assert.match(await page.locator("#receipt #hash").innerText(), /^sha256:/);
        assert.deepEqual(page.asked, initial ? [saveMessage] : []);
        const after = await contractBytes(s);
        assert.match(after.document.toString(), /650,001円/);
        assert.equal(JSON.parse(after.record).signers.filter(signer => signer.signed_at).length, count);
        assert.deepEqual(after.record, justSigned.record);
        const retry = await other.request.post(new URL("api/signing", other.url()).href,
            {data:{action:"sign", content_hash:oldHash, position:initial}});
        assert.equal(retry.status(),409);
        assert.deepEqual(await contractBytes(s),after);

        // A later edit must not report these already invalid seals as newly lost.
        await page.locator("#edit").click();
        await page.locator("#blocks textarea").first().fill("保存済みの別の改訂");
        await s.save();
        await page.waitForFunction(() => !document.querySelector("#save").disabled);
        assert.equal(await notice.isVisible(),false);
        assert.deepEqual(page.asked, initial ? [saveMessage] : []);
        await other.close();
    });
}

test("a signing status refresh failure after a successful save keeps the save receipt", async t => {
    const s = await open(t), {page} = s;
    await s.enter("contract");
    await editFee(page,"650,002");
    let saved = false;
    await page.route("**/api/document", async route => {
        const response = await route.fetch();
        assert.equal(response.status(),200);
        saved = true;
        await route.fulfill({response});
    }, {times:1});
    await page.route("**/api/signing", route => saved
        ? route.fulfill({status:503,contentType:"application/json",body:JSON.stringify({error:"再取得の試験"})})
        : route.continue());
    page.expectErrors = true;
    await s.save();
    await page.locator("#error",{hasText:"署名状態を読み込めませんでした。再取得の試験"}).waitFor();
    assert.match(await page.locator("#receipt #hash").innerText(), /^sha256:/);
    assert.equal(await page.locator("#receipt").isVisible(),true);
    assert.equal(await page.locator("#status").textContent(),"保存済み");
    assert.match(await s.read(samples.contract), /650,002円/);
});

const slideField = (page, slide, part) => page.locator("#edit-slide-" + slide.id + "-" + part);
const idFromNumber = n => String(n).padStart(26, "0");

async function sampleDeck(s) {
    return JSON.parse(await s.read(samples.slides));
}
async function replaceDeck(s, deck) {
    const source = JSON.stringify(deck, null, 2) + "\n";
    await fs.writeFile(path.join(s.dir, samples.slides), source);
    await s.enter("slides");
    return source;
}

// The allowed omissions correspond to serde skip_serializing_if in model/{mod,slides,block}.rs.
// Traverse typed owners only. Unknown objects, inline runs and opaque block payloads are compared verbatim.
const emptySlideDefaults = {
    root: {layouts:"array"},
    meta: {tags:"array"},
    slide: {notes_blocks:"array"},
    block: {attrs:"object", content:"array", children:"array"},
};
function normalizedDeck(deck) {
    const value = structuredClone(deck);
    function omit(owner, fields) {
        for (const [key, type] of Object.entries(fields)) {
            const v = owner[key];
            if (type === "array" ? Array.isArray(v) && v.length === 0
                : v && typeof v === "object" && !Array.isArray(v) && Object.keys(v).length === 0) delete owner[key];
        }
    }
    // The fixture's typed block kinds; all other kinds retain their entire JSON value.
    const known = new Set(["paragraph","list","list_item","table","table_row","table_cell"]);
    function visit(block) {
        if (!known.has(block.type)) return;
        omit(block, emptySlideDefaults.block);
        block.children?.forEach(visit);
    }
    omit(value, emptySlideDefaults.root);
    omit(value.meta, emptySlideDefaults.meta);
    for (const slide of value.slides) {
        omit(slide, emptySlideDefaults.slide);
        slide.notes_blocks?.forEach(visit);
        slide.blocks.forEach(g => g.items.forEach(visit));
    }
    return value;
}
function firstParagraph(blocks) {
    for (const block of blocks) {
        if (block.type === "paragraph" && block.content?.[0].t === "text") return block;
        const child = firstParagraph(block.children || []);
        if (child) return child;
    }
}

test("each slide keeps its edited title, body and notes, unknown JSON and unchanged file bytes", async t => {
    const s = await open(t), {page} = s;
    const deck = await sampleDeck(s);
    const slide = deck.slides[0], paragraph = firstParagraph(slide.blocks.flatMap(g => g.items));
    for (const owner of [deck, slide, paragraph]) {
        owner["x-note"] = [];
        owner["x-meta"] = {};
        owner["x-data"] = {ordered:[3,1,2], attrs:{}, content:[], nested:{tags:[], layouts:[]}};
    }
    deck.layouts = [];
    deck.meta.tags = [];
    slide.notes_blocks = [];
    deck.slides[1].notes_blocks = [
        {id:idFromNumber(110), type:"paragraph", content:[{t:"text", text:"補足の発表者ノート"}]},
        {id:idFromNumber(111), type:"plugin.note", attrs:{}, "x-notes":[]},
    ];
    paragraph.attrs = {};
    paragraph.children = [];
    slide.blocks[0].items.push({id:idFromNumber(99), type:"plugin.probe", attrs:{}, content:[], children:[], "x-extra":{notes_blocks:[]}});
    const documentHash = async () => {
        const result = await page.request.get(new URL("api/document",page.url()).href);
        assert.equal(result.status(),200);
        return (await result.json()).content_hash;
    };
    const absent = structuredClone(deck);
    delete absent.layouts;
    await replaceDeck(s, absent);
    const absentHash = await documentHash();
    const original = await replaceDeck(s, deck);
    assert.equal(await documentHash(), absentHash);
    await s.save();
    assert.equal(await s.read(samples.slides),original);

    const expected = structuredClone(deck);
    const entries = page.locator("#contents a, #contents button");
    await page.locator("#edit").click();
    for (const [i, slide] of expected.slides.entries()) {
        await entries.nth(i).click();
        const body = firstParagraph(slide.blocks.flatMap(g => g.items));
        slide.title = "スライド" + (i + 1) + "の確認用題名";
        body.content[0].text = "スライド" + (i + 1) + "の確認用本文";
        slide.notes = "スライド" + (i + 1) + "の確認用ノート";
        await slideField(page, slide, "title").fill(slide.title);
        await page.locator("#edit-" + body.id + "-0-text").fill(body.content[0].text);
        await slideField(page, slide, "notes").fill(slide.notes);
        if (slide.notes_blocks?.length) {
            const note = slide.notes_blocks[0];
            note.content[0].text = "編集した補足ノート";
            await page.locator("#edit-" + note.id + "-0-text").fill(note.content[0].text);
        }
    }
    await s.save();
    assert.deepEqual(normalizedDeck(JSON.parse(await s.read(samples.slides))), normalizedDeck(expected));
    await s.enter("slides");
    await page.locator("#edit").click();
    for (const [i, slide] of expected.slides.entries()) {
        await entries.nth(i).click();
        const body = firstParagraph(slide.blocks.flatMap(g => g.items));
        assert.equal(await slideField(page, slide, "title").inputValue(),slide.title);
        assert.equal(await page.locator("#edit-" + body.id + "-0-text").inputValue(),body.content[0].text);
        assert.equal(await slideField(page, slide, "notes").inputValue(),slide.notes);
        if (slide.notes_blocks?.length) {
            const note = slide.notes_blocks[0];
            assert.equal(await page.locator("#edit-" + note.id + "-0-text").inputValue(),note.content[0].text);
            await page.locator(".deck-notes details").getByText("原文を保持 · plugin.note", {exact:true}).waitFor();
        }
    }
});

const canvas = page => page.locator("#blocks [data-slide-canvas]");
const nextSlide = page => button(page, "次へ").click();
const previousSlide = page => button(page, "前へ").click();
test("slide dimensions follow each file on desktop and the list folds above the slide on a phone", async t => {
    const s = await open(t), {page} = s;
    const deck = await sampleDeck(s);
    for (const [width, height] of [[1920,1080],[1440,1080]]) {
        deck.size = {width,height};
        deck.layouts = [{name:"title", placeholders:[{role:"title",box:{x:240,y:108,w:960,h:216}}]}];
        await replaceDeck(s, deck);
        for (const viewport of [{width:1280,height:860},{width:1440,height:900},{width:390,height:800}]) {
            await page.setViewportSize(viewport);
            await canvas(page).waitFor();
            await page.waitForFunction(([w,h]) => {
                const r = document.querySelector("#blocks [data-slide-canvas]").getBoundingClientRect();
                return r.width > 0 && Math.abs(r.width / r.height / (w / h) - 1) <= 0.01;
            }, [width,height]);
            const frame = await canvas(page).boundingBox();
            assert.ok(frame.x >= 0 && frame.x + frame.width <= viewport.width + 1);
            const titleBox = await canvas(page).locator('[data-role="title"]').boundingBox();
            assert.ok(Math.abs((titleBox.x-frame.x)/frame.width - 0.125) < 0.002);
            assert.ok(Math.abs((titleBox.y-frame.y)/frame.height - 0.1) < 0.002);
            assert.ok(Math.abs(titleBox.width/frame.width - 0.5) < 0.002);
            assert.ok(Math.abs(titleBox.height/frame.height - 0.2) < 0.002);
            t.diagnostic(viewport.width + "×" + viewport.height + " file " + width + "×" + height + " canvas " + frame.width + "×" + frame.height);
            if (viewport.width === 390) {
                assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 390);
                assert.equal(await page.locator("#contents").isVisible(), false);
                const picker = page.getByRole("combobox", {name:"スライド一覧"});
                const folded = await picker.boundingBox();
                assert.ok(folded.y + folded.height <= frame.y + 1);
                await picker.selectOption({index:1});
                await page.locator("#edit").click();
                assert.equal(await canvas(page).locator("textarea").count(), 0);
                const field = slideField(page, deck.slides[1], "title");
                const fieldBox = await field.boundingBox();
                assert.ok(fieldBox.y >= frame.y + frame.height);
                await field.fill("スマートフォンの確認");
                await canvas(page).getByText("スマートフォンの確認", {exact:true}).waitFor();
                await field.fill(deck.slides[1].title);
                await page.locator("#read").click();
                await picker.selectOption({index:0});
            }
        }
    }
    // File layouts may extend past either paper edge. The phone can reach both
    // boxes without scrolling the toolbar, notes or document horizontally.
    deck.layouts[0].placeholders = [
        {role:"title",box:{x:-180,y:50,w:1400,h:180}},
        {role:"body",box:{x:1600,y:460,w:700,h:400}},
    ];
    const original = await replaceDeck(s, deck);
    const surface = page.locator(".deck-surface[data-wide]");
    await surface.waitFor();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth),390);
    const region = await surface.boundingBox();
    await surface.evaluate(el => { el.scrollLeft = 0; });
    assert.ok((await canvas(page).locator('[data-role="title"]').boundingBox()).x >= region.x - 1);
    await surface.evaluate(el => { el.scrollLeft = el.scrollWidth; });
    const body = await canvas(page).locator('[data-role="body"]').boundingBox();
    assert.ok(body.x + body.width <= region.x + region.width + 1);
    await s.save();
    assert.equal(await s.read(samples.slides), original);
});

test("all six standard layouts and an unknown layout retain every role and mark overflowing text", async t => {
    const s = await open(t), {page} = s;
    const deck = await sampleDeck(s);
    const layouts = ["title","title-and-body","two-column","image-full","section","blank","試験用の未知配置"];
    const words = [];
    let serial = 1;
    deck.slides = layouts.map((layout, i) => {
        const roles = layout === "two-column" ? ["left","right","補足"] : layout === "image-full" ? ["image"] : ["body"];
        const entries = roles.map(role => {
            const text = layout === "title-and-body" ? "はみ出しを確かめる本文。".repeat(150)
                : "固有の本文 " + layout + " " + role;
            return {role, items:[{id:idFromNumber(serial++),type:"paragraph",content:[{t:"text",text}]}]};
        });
        words.push(entries.map(g => g.items[0].content[0].text));
        return {id:idFromNumber(serial++), layout, title:"題名 " + (i + 1), blocks:entries, notes:"", hidden:i === 3};
    });
    const original = await replaceDeck(s, deck);
    for (const [i, slide] of deck.slides.entries()) {
        for (const text of words[i]) {
            const displayed = page.locator("#blocks").getByText(text, {exact:true});
            await displayed.waitFor();
            assert.equal(await displayed.textContent(), text);
        }
        if (slide.layout === "title-and-body") {
            await canvas(page).getByText("はみ出し", {exact:true}).waitFor();
            const textBounds = await canvas(page).getByText(words[i][0], {exact:true}).boundingBox();
            const notes = await page.locator(".deck-notes").boundingBox();
            assert.ok(notes.y >= textBounds.y + textBounds.height - 1, "notes follow the full text");
        }
        assert.equal(await page.locator("#contents button[aria-current]").count(),1);
        if (slide.hidden) assert.match(await page.locator("#contents button[aria-current]").innerText(), /非表示/);
        if (i + 1 < deck.slides.length) await nextSlide(page);
        else await page.getByText("レイアウト『試験用の未知配置』は未対応のため簡易表示", {exact:false}).waitFor();
    }
    await s.save();
    assert.equal(await s.read(samples.slides), original);
});

test("PageUp, PageDown and arrows preserve the active slide while editing title, body or notes", async t => {
    const s = await open(t), {page} = s;
    const deck = await sampleDeck(s);
    await s.enter("slides");
    await nextSlide(page);
    await page.locator("#edit").click();
    const slide = deck.slides[1];
    for (const field of [slideField(page, slide, "title"), canvas(page).getByLabel("箇条書きの本文", {exact:true}).first(), slideField(page, slide, "notes")]) {
        await field.focus();
        for (const key of ["PageDown","PageUp","ArrowDown","ArrowUp","ArrowLeft","ArrowRight"]) {
            await page.keyboard.press(key);
            assert.equal(await slideField(page, slide, "title").inputValue(), slide.title);
            assert.equal(await field.evaluate(f => document.activeElement === f), true);
        }
    }
    await page.locator("#read").click();
    await page.keyboard.press("PageDown");
    await canvas(page).getByText(deck.slides[2].title, {exact:true}).waitFor();
    await page.keyboard.press("PageUp");
    await canvas(page).getByText(slide.title, {exact:true}).waitFor();
    await previousSlide(page);
    await canvas(page).getByText(deck.slides[0].title, {exact:true}).waitFor();
});

require("./common-edit-checks.cjs").register(open);
