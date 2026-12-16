// Run like legacy-blocks.cjs: node --test, playwright-core, Chrome and a built office-web.
const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { createInterface } = require("node:readline");
const { test } = require("node:test");
const { pathToFileURL } = require("node:url");
const { chromium } = require("playwright-core");

const ui = path.resolve(__dirname, "../ui");
const invoice = path.resolve(__dirname, "../../../tests/fixtures/invoice.jsheet");
const logic = import(pathToFileURL(path.join(ui, "grid.js")));

async function launch(t, args) {
    const server = spawn(process.env.OFFICE_WEB_BIN || "office-web", args, {stdio: ["ignore", "pipe", "inherit"]});
    t.after(() => server.kill());
    const [url] = await Promise.race([
        once(createInterface({input: server.stdout}), "line"),
        once(server, "exit").then(([code]) => { throw Error("office-web exited with " + code); }),
    ]);
    const browser = await chromium.launch(process.env.CHROME_BIN
        ? {executablePath: process.env.CHROME_BIN} : {channel: "chrome"});
    t.after(() => browser.close());
    const page = await browser.newPage({viewport: {width: 1280, height: 800}});
    const problems = [];
    page.on("pageerror", e => problems.push(String(e)));
    page.on("console", m => { if (m.type() === "error" && !page.expectErrors) problems.push(m.text()); });
    t.after(() => assert.deepEqual(problems, []));
    return {page, url};
}
async function open(t, input) {
    const dir = await fs.mkdtemp(path.join(os.tmpdir(), "office-grid-"));
    t.after(() => fs.rm(dir, {recursive: true, force: true}));
    const file = path.join(dir, "sheet.jsheet");
    if (input) await fs.writeFile(file, typeof input === "string" ? input : JSON.stringify(input));
    const {page, url} = await launch(t, input ? [file, "0"] : ["--sample", file, "0"]);
    await page.goto(url);
    await page.locator(".grid td[aria-selected]").waitFor();
    const view = {
        page, file, url,
        at: () => page.locator("#cell-address").textContent(),
        bar: () => page.locator("#formula-input").inputValue(),
        note: () => page.locator("#cell-note").textContent(),
        cell: (row, column) => page.locator(`.grid tr[data-row="${row - 1}"] td[data-column="${column.charCodeAt(0) - 65}"]`),
        figure: name => page.locator(".figures div").filter({has: page.locator("dt", {hasText: new RegExp("^" + name + "$")})}).locator("button"),
        press: async (...keys) => { for (const key of keys) await page.keyboard.press(key); },
        tab: name => page.locator(".sheet-tabs button", {hasText: name}).click(),
        save: async () => {
            await page.locator("#save").click();
            await page.locator("#receipt").waitFor();
        },
        json: async () => JSON.parse(await fs.readFile(file, "utf8")),
    };
    return view;
}
const shows = (locator, text) => locator.filter({hasText: new RegExp("^" + text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + "$")}).waitFor({timeout: 10_000});

test("grid addresses, edges and tab order", async () => {
    const {address, parseAddress, moveBy, tabFrom, columnLetters} = await logic;
    for (const [index, letters] of [[0, "A"], [25, "Z"], [26, "AA"], [701, "ZZ"], [702, "AAA"]]) {
        assert.equal(columnLetters(index), letters);
        assert.deepEqual(parseAddress(letters.toLowerCase() + "12"), {row: 11, column: index});
    }
    assert.equal(address({row: 9, column: 27}), "AB10");
    for (const wrong of ["", "A0", "A", "1", "A1:B2", "A01"]) assert.equal(parseAddress(wrong), undefined);
    const size = {rows: 3, columns: 4};
    assert.deepEqual(moveBy({row: 0, column: 0}, -1, -1, size), {row: 0, column: 0});
    assert.deepEqual(moveBy({row: 1, column: 1}, 9, 9, size), {row: 2, column: 3});
    assert.deepEqual(tabFrom({row: 0, column: 3}, false, size), {row: 1, column: 0});
    assert.deepEqual(tabFrom({row: 1, column: 0}, true, size), {row: 0, column: 3});
    assert.equal(tabFrom({row: 2, column: 3}, false, size), undefined);
    assert.equal(tabFrom({row: 0, column: 0}, true, size), undefined);
});

test("typed input follows the column type and keeps every digit", async () => {
    const {parseInput, sourceText} = await logic;
    const number = {type: "number"}, yen = {type: "currency", currency: "JPY"}, rate = {type: "enum", values: ["10%", "8%（軽減）", "対象外"]};
    const value = (text, column) => parseInput(text, column).value;
    const digits = "900719925474099312345678.0000000000000007";
    for (const [text, expected] of [["１２", "12"], ["1,234.50", "1234.50"], ["ー３", "-3"], ["−3", "-3"], ["007", "7"], [".5", "0.5"], [digits, digits]])
        assert.deepEqual(value(text, number), {kind: "number", value: expected}, text);
    for (const [text, expected] of [["¥120,000", "120000"], ["￥５００", "500"], ["-¥5", "-5"], ["300円", "300"]])
        assert.deepEqual(value(text, yen), {kind: "number", value: expected}, text);
    for (const text of ["三", "1,23", "-", "1.2.3", "= 1 + 2"]) assert.ok(parseInput(text, number).error, text);
    assert.match(parseInput("1.5", yen).error, /整数/);
    assert.deepEqual(value("8", rate), {kind: "text", value: "8%（軽減）"});
    assert.deepEqual(value("１０％", rate), {kind: "text", value: "10%"});
    assert.match(parseInput("5%", rate).error, /「10%」/);
    assert.deepEqual(value("2026/2/3", {type: "date"}), {kind: "text", value: "2026-02-03"});
    assert.ok(parseInput("2026-02-30", {type: "date"}).error);
    assert.deepEqual(value("", yen), {kind: "empty"});
    // Layout cells infer the type; codes and quoted digits stay text.
    for (const [text, expected] of [["1,200", {kind: "number", value: "1200"}], ["0120", {kind: "text", value: "0120"}],
        ["'120", {kind: "text", value: "120"}], ["＝ A1", {kind: "text", value: "= A1"}], ["TRUE", {kind: "bool", value: true}]])
        assert.deepEqual(value(text), expected, text);
    for (const original of [{kind: "text", value: "120"}, {kind: "text", value: "'x"}, {kind: "text", value: "= A1 "}, {kind: "text", value: " a\nb"}, {kind: "bool", value: false}])
        assert.deepEqual(value(sourceText(original)), original);
});

test("the sample estimate opens as a calculated grid and the selection moves by mouse and keyboard", async t => {
    const s = await open(t), {page} = s;
    assert.deepEqual(await page.locator(".letters th").allTextContents(), ["", "A", "B", "C", "D", "E", "F"]);
    assert.deepEqual(await page.locator(".grid tbody th").allTextContents(), ["1", "2", "3", "4", "5", "6", "7", "8"]);
    await shows(s.cell(2, "F"), "¥360,000");
    await shows(s.figure("見積合計"), "¥631,702");
    assert.equal(await s.at(), "A1");
    await s.press("ArrowRight", "ArrowDown");
    assert.equal(await s.at(), "B2");
    assert.equal(await s.bar(), "3");
    await s.press("Tab", "Tab", "Shift+Tab");
    assert.equal(await s.at(), "C2");
    await s.press("Enter");
    assert.equal(await s.at(), "B3", "Enter returns to the column where Tab started");
    await s.press("Shift+Enter", "End", "Control+End");
    assert.equal(await s.at(), "F8");
    await s.press("ArrowDown", "ArrowRight");
    assert.equal(await s.at(), "F8");
    await s.press("Control+Home", "Shift+Tab");
    assert.notEqual(await page.evaluate(() => document.activeElement.id), "cell-editor", "Shift+Tab leaves at the first cell");
    await s.cell(4, "F").click();
    assert.equal(await s.at(), "F4");
    assert.equal(await s.bar(), "= 数量 * 単価");
    await page.keyboard.type("9");
    assert.match(await s.note(), /「金額」は列の式で計算します/);
    await shows(s.cell(4, "F"), "¥38,400");
    assert.equal(await page.locator(".grid td[aria-selected]").count(), 1);
    await s.tab("見積書");
    await shows(s.cell(14, "B"), "¥631,702");
    await shows(s.cell(5, "E"), "2027年1月31日");
    await s.cell(14, "B").click();
    assert.equal(await s.bar(), "= B13 + C13");
    assert.ok(!(await page.locator("body").innerText()).includes("未評価"));
});

test("edits recalculate at once, survive saving and reopen with the same formulas and values", async t => {
    const s = await open(t), {page} = s;
    const before = await s.json();
    await s.cell(2, "B").click();
    await page.keyboard.type("5");
    assert.equal(await s.bar(), "5");
    await s.press("Enter");
    assert.equal(await s.at(), "B3");
    await shows(s.cell(2, "F"), "¥600,000");
    await shows(s.figure("見積合計"), "¥895,702");
    assert.equal(await page.locator("#status").textContent(), "未保存の変更あり");
    assert.deepEqual(await s.json(), before, "calculating does not write the file");
    await s.cell(3, "D").dblclick();
    assert.equal(await page.locator("#cell-editor").inputValue(), "48000");
    await s.press("Backspace", "Backspace", "Backspace");
    await page.keyboard.type("，５００");
    await s.press("Escape");
    await shows(s.cell(3, "D"), "¥48,000");
    await s.press("F2", "Home");
    await page.keyboard.type("1");
    await s.press("Tab");
    assert.equal(await s.at(), "E3");
    await shows(s.cell(3, "F"), "¥148,000");
    // Rapid input: every key belongs to the cell selected at that moment.
    await s.cell(4, "B").click();
    for (const n of ["1", "2", "3"]) { await page.keyboard.type(n); await s.press("Enter"); }
    await shows(s.cell(4, "F"), "¥3,200");
    await shows(s.cell(5, "F"), "¥900");
    await shows(s.cell(6, "F"), "¥330");
    // Formula bar, formula editing and a new cell on the layout sheet.
    await s.tab("見積書");
    await s.cell(14, "B").click();
    await page.locator("#formula-input").fill("= B13 + C13 - 1000");
    await s.press("Enter");
    assert.equal(await s.at(), "B15");
    await s.cell(17, "B").click();
    await page.keyboard.type("= SUM(明細.数量)");
    await s.press("Enter");
    await shows(s.cell(17, "B"), "17");
    const total = await s.cell(14, "B").textContent();
    // The number of rows drawn below these depends on the scroll position.
    const filled = async () => (await page.locator(".grid tbody").innerText()).split("\n").slice(0, 17);
    const shown = await filled();
    await s.save();
    assert.equal(await s.at(), "B18", "the place is kept after saving");
    assert.equal(await page.locator("#status").textContent(), "保存済み");
    await page.reload();
    await s.tab("見積書");
    await shows(s.cell(14, "B"), total);
    assert.deepEqual(await filled(), shown);
    await s.cell(14, "B").click();
    assert.equal(await s.bar(), "= B13 + C13 - 1000");
    const after = await s.json(), [details, layout] = before.sheets;
    const set = (row, column, value) => { details.rows[row].cells[details.columns[column].id] = value; };
    set(1, 1, 5); set(2, 3, 148000); set(3, 1, 1); set(4, 1, 2); set(5, 1, 3);
    layout.cells.find(c => c.ref === "B14").value = "= B13 + C13 - 1000";
    layout.cells.push({ref: "B17", value: "= SUM(明細.数量)"});
    assert.deepEqual(after, before);
});

test("wrong input stays open with its reason and calculation errors explain themselves", async t => {
    const s = await open(t), {page} = s;
    await s.cell(1, "B").click();
    await page.keyboard.type("三個");
    await s.press("Enter");
    assert.equal(await s.at(), "B1");
    assert.match(await s.note(), /数値を入力してください/);
    await page.locator("#save").click();
    assert.equal(await page.locator("#receipt").isVisible(), false, "unfinished input is not saved around");
    await s.cell(4, "D").click();
    assert.equal(await s.at(), "B1");
    await s.press("Escape", "Delete");
    await shows(s.cell(1, "F"), "—");
    await shows(s.figure("見積合計"), "¥554,702");
    await s.cell(1, "F").click();
    assert.match(await s.note(), /セルが空のため、結果も空です/);
    await s.cell(1, "B").click();
    await page.keyboard.type("2");
    await s.press("Enter");
    await shows(s.figure("見積合計"), "¥631,702");
    assert.equal(await page.locator("#status").textContent(), "保存済み", "restoring the value leaves nothing to save");
    await s.tab("見積書");
    for (const [formula, label, reason] of [["= 1 / 0", "0で割っています", /計算できません/], ["= VLOOKUPX(1)", "対応外の式", /関数 VLOOKUPX には対応していません/],
        ["= B18", "循環参照", /循環/], ["= 明細.ない列", "参照先なし", /ない列/]]) {
        await s.cell(18, "B").click();
        await page.keyboard.type(formula);
        await s.press("Enter", "ArrowUp");
        await shows(s.cell(18, "B"), label);
        assert.match(await s.note(), reason);
    }
    await s.cell(13, "B").click();
    await page.keyboard.type("= 1 / 0");
    await s.press("Enter");
    await shows(s.figure("見積合計"), "0で割っています");
    assert.match(await s.note(), /見積書 B13/, "the total names the cell where the error started");
    assert.ok(!(await page.locator("body").innerText()).includes("未評価"));
});

test("choices, kana conversion, pasted text and the reading mode keep the grid consistent", async t => {
    const s = await open(t), {page} = s;
    await s.cell(6, "E").dblclick();
    assert.deepEqual(await page.locator(".cell-options li").allTextContents(), ["10%", "8%（軽減）", "対象外"]);
    await s.press("ArrowUp", "Enter");
    await shows(s.cell(6, "E"), "10%");
    await shows(s.figure("消費税額"), "¥56,928");
    await s.cell(7, "E").dblclick();
    await page.locator(".cell-options li", {hasText: "対象外"}).click();
    await shows(s.cell(7, "E"), "対象外");
    // Kana conversion starts on the selected cell; its Enter must not move the selection.
    await s.cell(1, "A").click();
    const ime = await page.context().newCDPSession(page);
    await ime.send("Input.imeSetComposition", {text: "てんけん", selectionStart: 4, selectionEnd: 4});
    assert.equal(await page.locator("#cell-editor").getAttribute("data-editing"), "");
    await page.locator("#cell-editor").dispatchEvent("keydown", {key: "Enter", keyCode: 229, isComposing: true});
    assert.equal(await s.at(), "A1");
    await ime.send("Input.insertText", {text: "点検"});
    await s.press("Enter");
    await shows(s.cell(1, "A"), "点検");
    const paste = text => page.evaluate(value => {
        const data = new DataTransfer();
        data.setData("text/plain", value);
        document.activeElement.dispatchEvent(new ClipboardEvent("paste", {clipboardData: data, bubbles: true, cancelable: true}));
    }, text);
    await s.cell(2, "B").click();
    await paste("1\t2\n3");
    assert.match(await s.note(), /複数のセル/);
    await paste("7\r\n");
    await s.press("Enter");
    await shows(s.cell(2, "F"), "¥840,000");
    await page.locator("#read").click();
    await s.cell(2, "B").click();
    await page.keyboard.type("1");
    assert.match(await s.note(), /閲覧モード/);
    await shows(s.cell(2, "B"), "7");
    await page.locator("#edit").click();
    await s.save();
    assert.equal((await s.json()).sheets[0].rows[0].cells[(await s.json()).sheets[0].columns[0].id], "点検");
});

test("a long sheet draws only nearby rows, follows the selection and keeps unknown data", async t => {
    const source = JSON.parse(await fs.readFile(invoice, "utf8")), table = source.sheets[0];
    const id = n => "01J9Z3K7Q8M2N4P6R8T0V" + String(n).padStart(5, "0");
    const row = table.rows[0];
    table.rows = Array.from({length: 2000}, (_, n) => ({id: id(n), cells: {...row.cells}, "x-row": {n: [null, n]}}));
    table["x-view"] = {palette: [1, null]};
    source.sheets.push({id: id(99999), kind: "plugin.chart", name: "グラフ", payload: {a: [1]}});
    source["x-origin"] = {tool: "外部"};
    const s = await open(t, source), {page} = s;
    assert.ok(await page.locator(".grid tbody tr").count() < 60);
    await s.press("Control+End");
    assert.equal(await s.at(), "E2000");
    const inside = () => page.evaluate(() => {
        const cell = document.querySelector(".grid td[aria-selected]").getBoundingClientRect(), box = document.querySelector(".grid-scroll").getBoundingClientRect();
        return cell.top >= box.top + 60 && cell.bottom <= box.bottom && cell.left >= box.left + 40 && cell.right <= box.right;
    });
    assert.ok(await inside());
    await s.press("ArrowLeft", "ArrowLeft", "ArrowLeft");
    for (let n = 0; n < 40; n++) await s.press("ArrowUp");
    assert.equal(await s.at(), "B1960");
    assert.ok(await inside());
    await page.keyboard.type("4");
    await s.press("Enter");
    await shows(s.cell(1960, "E"), "¥480,000");
    await s.press("PageUp", "Control+ArrowUp");
    assert.equal(await s.at(), "B1");
    assert.ok(await inside());
    await s.tab("グラフ");
    assert.match(await page.locator(".sheet-app > .section-meta").textContent(), /未対応のシート種別/);
    await s.tab("請求書");
    await shows(s.cell(3, "A"), "720,120,000 円");
    await s.save();
    table.rows[1959].cells[table.columns[1].id] = 4;
    assert.deepEqual(await s.json(), source);
});

test("refused and failed calculations never hide behind an old result", async t => {
    const s = await open(t), {page} = s;
    await page.route("**/api/evaluate", route => route.fulfill({json: {rejected: "試験の理由"}}), {times: 1});
    await s.cell(1, "B").click();
    await page.keyboard.type("9");
    await s.press("Enter");
    await page.locator("#cell-note", {hasText: "明細 B1 の入力は反映していません。試験の理由"}).waitFor();
    assert.equal(await s.at(), "B1");
    await shows(s.cell(1, "B"), "2");
    page.expectErrors = true;
    await fs.appendFile(s.file, "\n");
    await page.keyboard.type("9");
    await s.press("Enter");
    await page.locator("#error", {hasText: "別の操作で更新"}).waitFor();
    assert.match(await s.note(), /再計算できていません/);
    await shows(s.cell(1, "B"), "9");
    assert.equal(await page.locator(".sheet-app").getAttribute("data-stale"), "");
    assert.equal(await page.locator("#status").textContent(), "未保存の変更あり");
});

test("the desktop entry opens the sample and evaluates through its commands", async t => {
    const s = await open(t), {page, url} = s;
    const fontNames = [
        "NotoSansCJKjp-Regular.otf", "NotoSansCJKjp-Bold.otf",
        "NotoSerifCJKjp-Regular.otf", "NotoSerifCJKjp-Bold.otf",
    ];
    const documentCommands = ["current_document", "open_sample", "evaluate_document", "save_document"];
    await page.exposeFunction("forward", async (command, args) => {
        switch (command) {
        case "body_font":
            assert.ok(fontNames.includes(args.name), "unregistered font: " + args.name);
            return fs.readFile(path.join(__dirname, "../../office-pdf/assets", args.name), "base64");
        case "current_document":
            return null;
        case "open_sample":
        case "evaluate_document":
        case "save_document": {
            const endpoint = command === "evaluate_document" ? "api/evaluate" : "api/document";
            const reply = await fetch(url + endpoint, args.request && {
                method: "POST", body: JSON.stringify(args.request), headers: {"Content-Type": "application/json"},
            });
            return {...await reply.json(), selection: 1};
        }
        default:
            throw new Error("unregistered desktop command: " + command);
        }
    });
    await page.addInitScript(() => {
        window.calls = [];
        window.__TAURI__ = {core: {invoke: async (command, args = {}) => {
            window.calls.push({command, name: args.name});
            const result = await window.forward(command, args);
            if (command !== "body_font") return result;
            // Base64 crosses the Playwright binding. The real Tauri command returns an ArrayBuffer.
            const binary = atob(result);
            const bytes = new Uint8Array(binary.length);
            for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
            return bytes.buffer;
        }}};
    });
    await page.reload();
    await page.locator("#status", {hasText: "「見積書サンプル」を選んでください"}).waitFor();
    await page.locator("#open-sample").click();
    await shows(s.figure("見積合計"), "¥631,702");
    await s.press("ArrowRight");
    await page.keyboard.type("3");
    await s.press("Enter");
    await shows(s.cell(1, "F"), "¥105,000");
    await s.save();
    assert.ok(await page.locator("#error").isHidden());
    assert.ok(await s.figure("見積合計").isVisible());
    const calls = await page.evaluate(() => window.calls);
    const allowedCommands = [...documentCommands, "body_font"];
    assert.deepEqual(calls.filter(c => !allowedCommands.includes(c.command)), []);
    assert.equal(calls.length, 8);
    assert.deepEqual(calls.filter(c => c.command !== "body_font").map(c => c.command), documentCommands);
    assert.deepEqual(calls.filter(c => c.command === "body_font").map(c => c.name).sort(), [...fontNames].sort());
});

test("rectangular selection and quoted TSV round-trip across reversed selections and empty rows", async () => {
    const {rectangle,clipboardText,clipboardRows,pasteArea}=await logic;
    assert.deepEqual(rectangle({row:4,column:2},{row:1,column:1}),{top:1,bottom:4,left:1,right:2});
    for(const rows of [[["1","日本語"],["= B10",'短い"引用"']], [["a\tb","c\nd"]], [["末尾"],[""]], [[""]]]) {
        assert.deepEqual(clipboardRows(clipboardText(rows)),rows);
    }
    assert.deepEqual(clipboardRows("a\tb\r\nc\td\r\n"),[["a","b"],["c","d"]]);
    assert.equal(clipboardRows("a\tb\nc"),undefined);
    assert.deepEqual(pasteArea({row:1,column:1},{row:2,column:2},[["入力"]],{rows:3,columns:3}),
        {top:1,left:1,rows:2,columns:2});
    assert.equal(pasteArea({row:1,column:1},{row:1,column:1},[["a","b"]],{rows:2,columns:2}),undefined);
});

test("Web grid copies formulas literally and pastes a selected rectangle as one reversible edit", async t=>{
    const s=await open(t), {page}=s;
    await s.tab("見積書");
    await s.cell(19,"B").click();
    await s.press("Shift+ArrowRight","Shift+ArrowDown");
    assert.equal(await s.at(),"B19:C20");
    assert.equal(await page.locator(".grid td[aria-selected=true]").count(),4);
    const preview=page.waitForResponse(r=>r.url().endsWith("/api/evaluate") && r.request().method()==="POST");
    await page.evaluate(()=>{
        const data=new DataTransfer();data.setData("text/plain","= B10\t3\n4\t5");
        document.querySelector("#cell-editor").dispatchEvent(new ClipboardEvent("paste",{clipboardData:data,bubbles:true,cancelable:true}));
    });
    const view=await (await preview).json();
    assert.equal(view.inverse[0][0].operation.kind,"paste");
    await shows(s.cell(20,"C"),"5");
    await s.cell(19,"B").click();await s.cell(20,"C").click({modifiers:["Shift"]});
    const copied=await page.evaluate(()=>{
        const data=new DataTransfer();
        document.querySelector("#cell-editor").dispatchEvent(new ClipboardEvent("copy",{clipboardData:data,bubbles:true,cancelable:true}));
        return data.getData("text/plain");
    });
    assert.equal(copied,"= B10\t3\n4\t5");
    await page.context().grantPermissions(["clipboard-read","clipboard-write"],{origin:new URL(s.url).origin});
    await s.press("Control+c");
    assert.equal(await page.evaluate(()=>navigator.clipboard.readText()),copied);
    await s.cell(19,"D").click();
    const transfer=page.waitForResponse(r=>r.url().endsWith("/api/evaluate") && r.request().method()==="POST");
    await s.press("Control+v");
    assert.equal((await (await transfer).json()).inverse[0][0].operation.cells.length,4);
    await shows(s.cell(20,"E"),"5");
    await s.save();
    const values=(await s.json()).sheets[1].cells;
    for (const at of ["B19","D19"]) assert.ok(values.some(c=>c.ref===at && c.value==="= B10"));
});

test("sheet toolbar edits table and layout dimensions and persists manual and automatic widths", async t=>{
    const s=await open(t), {page}=s;
    const button=name=>page.getByRole("button",{name,exact:true});
    const action=async name=>{
        const response=page.waitForResponse(r=>r.url().endsWith("/api/evaluate") && r.request().method()==="POST");
        await button(name).click();
        const body=await (await response).json();assert.ok(body.inverse?.length,body.rejected);
        await page.waitForFunction(()=>!document.querySelector(".sheet-tools button").disabled);
    };
    const baseline=await s.json(), table=baseline.sheets[0];
    await action("行を追加");
    assert.equal(await page.locator(".grid").getAttribute("aria-rowcount"),String(table.rows.length+3));
    await s.cell(2,"A").click();await action("行を削除");
    await button("列を追加").click();
    await page.getByRole("dialog").getByLabel("列名").fill("納品先");
    await action("追加");
    await s.cell(1,"B").click();await page.getByLabel("列幅 (px)").fill("192");await action("幅を適用");
    await s.save();
    await page.reload();await page.locator(".grid td[aria-selected]").waitFor();
    assert.equal((await s.json()).sheets[0].columns[1].width_px,192);
    assert.equal(await page.locator(".grid col").nth(2).evaluate(c=>c.style.width),"192px");
    await s.cell(1,"B").click();await action("自動幅");await action("列を削除");
    await s.tab("見積書");await s.cell(2,"B").click();
    await page.getByLabel("列幅 (px)").fill("12");await action("幅を適用");
    assert.equal(await page.locator(".grid col").nth(2).evaluate(c=>c.style.width),"24px");
    await action("行を追加");await action("列を追加");await s.save();
    const persisted=(await s.json()).sheets;
    assert.deepEqual(persisted[0],table);
    assert.equal(persisted[1].grid.column_widths_px.B,12);
    assert.equal(persisted[1].grid.rows,baseline.sheets[1].grid.rows+1);
    assert.equal(persisted[1].grid.columns,baseline.sheets[1].grid.columns+1);
    await page.reload();await s.tab("見積書");await s.cell(2,"B").click();await action("自動幅");await s.save();
    assert.equal((await s.json()).sheets[1].grid.column_widths_px,undefined);
});
