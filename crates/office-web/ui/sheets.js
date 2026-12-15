import { element } from "./dom.js";
import { address, choices, clipboardRows, clipboardText, columnLetters, newSheetId, pasteArea, rectangle, moveBy, parseAddress, parseInput, sameValue, sourceText, tabFrom } from "./grid.js";
const ROW = 28, LETTERS = 24, NAMES = 44, ROW_HEADER = 48, OVERSCAN = 8;
// Wider grids are cut here; the number shown is stated below the grid.
const MAX_COLUMNS = 200, MAX_ROWS = 1_000_000;
const blank = { kind: "empty", text: "" };
const hint = "入力で編集　Enterで下へ　Tabで右へ　F2で続きから編集　Escで取り消し";
const textWidth = (text) => Math.max(...text.split("\n").map(line => [...line].reduce((sum, c) => sum + (c.charCodeAt(0) > 0xff ? 14.5 : 8.3), 0)));
export class SheetGrid {
    host;
    element = element("section", undefined, "sheet-app");
    sheets = [];
    base = [];
    figures = [];
    // Scalar drafts are coalesced between structural/range operations only.
    prefix = [];
    action;
    anchor;
    dragging = false;
    accepted = new Map();
    queue = [];
    /** Accepted edits whose result is unknown because a calculation failed. */
    unsynced = new Map();
    waiting = [];
    running = false;
    refused = false;
    epoch = 0;
    active = 0;
    editable = true;
    composing = false;
    up;
    down;
    deleteRow;
    deleteColumn;
    places = new Map();
    widths = new Map();
    layouts = new Map();
    editing;
    choice = -1;
    tabColumn;
    problem = "";
    tools = element("div", undefined, "sheet-tools");
    insertSide = element("select");
    widthInput = element("input");
    name = element("output", "", "cell-address");
    bar = element("textarea");
    note = element("p", hint, "cell-note");
    live = element("p", "", "visually-hidden");
    strip = element("dl", undefined, "figures");
    scroller = element("div", undefined, "grid-scroll");
    canvas = element("div", undefined, "grid-canvas");
    table = element("table", undefined, "grid");
    columns = element("colgroup");
    head = element("thead");
    body = element("tbody");
    editor = element("textarea", undefined, "cell-editor");
    options = element("ul", undefined, "cell-options");
    notice = element("p", "", "section-meta");
    tabs = element("nav", undefined, "sheet-tabs");
    constructor(host) {
        this.host = host;
        this.bar.id = "formula-input";
        this.bar.rows = 1;
        this.bar.setAttribute("aria-label", "選択セルの値または数式");
        this.name.id = "cell-address";
        this.note.id = "cell-note";
        this.live.setAttribute("aria-live", "polite");
        this.editor.id = "cell-editor";
        this.editor.rows = 1;
        for (const field of [this.bar, this.editor]) {
            field.spellcheck = false;
            field.autocomplete = "off";
        }
        this.editor.setAttribute("aria-describedby", "cell-note");
        this.options.setAttribute("role", "listbox");
        this.options.setAttribute("aria-label", "選択肢");
        this.options.hidden = true;
        this.tabs.setAttribute("aria-label", "シート");
        this.strip.setAttribute("aria-label", "主な計算結果");
        this.table.setAttribute("role", "grid");
        const formula = element("div", undefined, "formula-bar");
        const sign = element("span", "fx", "fx");
        sign.setAttribute("aria-hidden", "true");
        formula.append(this.name, sign, this.bar);
        this.table.append(this.columns, this.head, this.body);
        this.canvas.append(this.table, this.editor, this.options);
        this.scroller.append(this.canvas);
        if (this.host.web) {
            this.tools.setAttribute("role", "group");
            this.tools.setAttribute("aria-label", "行・列と範囲の操作");
            this.insertSide.setAttribute("aria-label", "行・列を追加する位置");
            this.insertSide.add(new Option("選択の前", "before"));
            this.insertSide.add(new Option("選択の後", "after", true, true));
            this.tools.append(this.insertSide);
            this.addTool("行を追加", () => this.structure("row", true));
            this.deleteRow = this.addTool("行を削除", () => this.structure("row", false));
            this.up = this.addTool("行を上へ", () => this.moveRow(-1));
            this.down = this.addTool("行を下へ", () => this.moveRow(1));
            this.addTool("列を追加", () => this.structure("column", true));
            this.deleteColumn = this.addTool("列を削除", () => this.structure("column", false));
            this.addTool("範囲をコピー", async () => {
                try {
                    await navigator.clipboard.writeText(this.copyText());
                }
                catch {
                    this.warn("コピーするには Ctrl+C または ⌘C を押してください。");
                }
            });
            this.addTool("範囲を消去", () => this.clearRange());
            this.addTool("貼り付け", async () => {
                try {
                    this.paste(await navigator.clipboard.readText());
                }
                catch {
                    this.warn("貼り付けるには Ctrl+V または ⌘V を押してください。");
                }
            });
            const label = element("label", "列幅 (px) ");
            this.widthInput.type = "number";
            this.widthInput.min = "1";
            this.widthInput.max = "4096";
            this.widthInput.step = "1";
            this.widthInput.placeholder = "自動";
            label.append(this.widthInput);
            this.tools.append(label);
            this.addTool("幅を適用", () => this.setWidth());
            this.addTool("自動幅", () => void this.operate({ kind: "set_width", column: this.at.column + 1, width_px: null }));
            this.widthInput.addEventListener("keydown", e => {
                if (e.key === "Enter" && !e.isComposing) {
                    e.preventDefault();
                    this.setWidth();
                }
            });
        }
        this.element.append(formula, this.tools, this.note, this.strip, this.scroller, this.notice, this.tabs, this.live);
        this.scroller.addEventListener("scroll", () => this.drawBody());
        new ResizeObserver(() => this.drawBody()).observe(this.scroller);
        this.table.addEventListener("mousedown", e => this.press(e));
        this.editor.addEventListener("mousedown", e => {
            if (this.host.web && !this.editing && e.button === 0) {
                this.select(this.at, e.shiftKey);
                this.dragging = true;
            }
        });
        this.scroller.addEventListener("mousemove", e => {
            if (!this.dragging || this.editing || !(e.buttons & 1) || this.action)
                return;
            const td = e.target.closest("td[data-column]");
            const row = td?.closest("tr")?.dataset.row;
            if (row !== undefined && td) {
                const to = { row: Number(row), column: Number(td.dataset.column) };
                if (to.row !== this.at.row || to.column !== this.at.column)
                    this.select(to, true);
            }
        });
        window.addEventListener("mouseup", () => { this.dragging = false; });
        this.table.addEventListener("dblclick", e => {
            if (e.target.closest("th") || this.editing)
                return;
            this.begin("caret");
        });
        this.editor.addEventListener("keydown", e => this.key(e));
        for (const field of [this.bar, this.editor]) {
            field.addEventListener("compositionstart", () => { this.composing = true; });
            field.addEventListener("compositionend", () => { this.composing = false; });
            if (this.host.web)
                field.addEventListener("blur", e => {
                    if (e.relatedTarget && e.relatedTarget !== this.bar && e.relatedTarget !== this.editor && !this.options.contains(e.relatedTarget) && this.editing)
                        this.commit();
                });
        }
        this.editor.addEventListener("compositionstart", () => { if (!this.editing)
            this.begin("type", ""); });
        this.editor.addEventListener("input", () => {
            if (!this.editing)
                this.begin("type", this.editor.value);
            else
                this.typed(this.editor.value, this.editor);
        });
        this.editor.addEventListener("copy", e => {
            const cell = this.cell();
            if (this.editing || !cell)
                return;
            e.preventDefault();
            e.clipboardData?.setData("text/plain", this.copyText());
        });
        this.editor.addEventListener("paste", e => {
            if (this.editing || !this.editable || !e.clipboardData)
                return;
            e.preventDefault();
            this.paste(e.clipboardData.getData("text/plain"));
        });
        this.bar.addEventListener("input", () => {
            if (!this.editing)
                this.begin("caret", this.bar.value, this.bar);
            else
                this.typed(this.bar.value, this.bar);
        });
        this.bar.addEventListener("keydown", e => {
            if (e.isComposing || e.keyCode === 229)
                return;
            if (e.key === "Escape") {
                e.preventDefault();
                this.cancel();
                this.focus();
            }
            else if ((e.key === "Enter" && !e.altKey) || (e.key === "Tab" && this.editing)) {
                e.preventDefault();
                if (this.commit()) {
                    this.step(e);
                    this.focus();
                }
            }
        });
        this.options.addEventListener("mousedown", e => {
            const item = e.target.closest("li");
            e.preventDefault();
            if (!item)
                return;
            this.typed(item.textContent ?? "");
            this.commit();
        });
    }
    addTool(label, run) {
        const button = element("button", label);
        button.type = "button";
        button.addEventListener("click", run);
        this.tools.append(button);
        return button;
    }
    moveRow(step) {
        const s = this.sheet, index = this.at.row;
        if (s?.kind !== "table" || !s.rows[index + step] || !s.rows[index])
            return;
        const column = this.at.column;
        void this.operate({ kind: "move_row", index, to: index + step, id: s.rows[index].id }).then(ok => {
            if (ok) {
                this.select({ row: index + step, column });
                this.focus();
            }
        });
    }
    clearRange() {
        const { top, bottom, left, right } = this.region();
        if ((bottom - top + 1) * (right - left + 1) > 1000) {
            this.warn("1〜1000セルの範囲を指定してください。");
            return;
        }
        const cells = [];
        for (let row = top; row <= bottom; row++) {
            for (let column = left; column <= right; column++) {
                const cell = this.cell({ row, column });
                if (!cell || cell.locked) {
                    this.warn(cell?.locked ?? "この範囲を消去できません。");
                    return;
                }
                cells.push({ target: cell.target, value: { kind: "empty" } });
            }
        }
        void this.operate({ kind: "paste", cells });
    }
    selecting(target) { return target === this.editor && !this.editing; }
    setWidth() {
        const width = this.widthInput.valueAsNumber;
        if (!Number.isInteger(width) || width < 1 || width > 4096) {
            this.warn("列幅は1〜4096の整数で入力してください。");
            return;
        }
        void this.operate({ kind: "set_width", column: this.at.column + 1, width_px: width });
    }
    structure(axis, insert) {
        const sheet = this.sheet;
        if (this.action || !sheet || sheet.kind === "unknown" || !this.editable || !this.commit())
            return;
        const r = this.region(), first = axis === "row" ? r.top : r.left, last = axis === "row" ? r.bottom : r.right;
        const index = insert && this.insertSide.value === "after" ? last + 1 : first;
        if (sheet.kind === "layout") {
            void this.operate({ kind: "layout_splice", change: { axis, insert, index: index + 1, count: insert ? 1 : last - first + 1 } });
        }
        else if (axis === "row" && insert) {
            void this.operate({ kind: "insert_row", index: Math.min(index, sheet.rows.length), row: { id: newSheetId(), cells: {} } });
        }
        else if (axis === "column" && insert) {
            this.newColumn(Math.min(index, sheet.columns.length));
        }
        else {
            const entries = axis === "row" ? sheet.rows : sheet.columns;
            if (!entries[first])
                return;
            // Descending indices keep every original row or column addressable in the atomic batch.
            const operations = [];
            for (let i = last; i >= first; i--)
                operations.push({ kind: axis === "row" ? "delete_row" : "delete_column", index: i, id: entries[i].id });
            void this.operate(operations);
        }
    }
    newColumn(index) {
        const dialog = element("dialog"), form = element("form"), heading = element("h2", "列を追加");
        dialog.setAttribute("aria-label", "列を追加");
        const label = element("label", "列名 "), name = element("input");
        name.required = true;
        name.autocomplete = "off";
        label.append(name);
        const typeLabel = element("label", "種類 "), type = element("select");
        for (const [value, text] of [["text", "文字列"], ["number", "数値"], ["currency", "金額"], ["bool", "真偽値"], ["date", "日付"]])
            type.add(new Option(text, value));
        typeLabel.append(type);
        const add = element("button", "追加"), cancel = element("button", "キャンセル");
        add.type = "submit";
        cancel.type = "button";
        cancel.addEventListener("click", () => dialog.close());
        form.append(heading, label, typeLabel, add, cancel);
        dialog.append(form);
        this.element.append(dialog);
        form.addEventListener("submit", e => {
            e.preventDefault();
            const title = name.value.trim();
            if (!title) {
                name.focus();
                return;
            }
            dialog.close();
            void this.operate({ kind: "insert_column", index, column: { id: newSheetId(), name: title, type: type.value } });
        });
        dialog.addEventListener("close", () => dialog.remove(), { once: true });
        dialog.showModal();
        name.focus();
    }
    region() { return rectangle(this.anchor ?? this.at, this.at); }
    copyText() {
        const { top, bottom, left, right } = this.region(), rows = [];
        for (let r = top; r <= bottom; r++) {
            const values = [];
            for (let c = left; c <= right; c++) {
                const cell = this.cell({ row: r, column: c });
                values.push(!cell ? "" : (cell.column && this.isFormula(cell)) || cell.value.kind === "protected" ?
                    (cell.display.kind === "blank" ? "" : cell.display.text) : sourceText(cell.value, cell.column));
            }
            rows.push(values);
        }
        return clipboardText(rows);
    }
    paste(source) {
        if (this.action || !this.editable || !this.sheet || !this.commit())
            return;
        const matrix = clipboardRows(source);
        if (!matrix)
            return this.warn("複数のセルは、各行の列数をそろえた範囲で貼り付けてください。");
        const { top, bottom, left, right } = this.region();
        if (!this.host.web && top === bottom && left === right && matrix.length === 1 && matrix[0].length === 1) {
            this.begin("type", matrix[0][0]);
            return;
        }
        if (!this.host.web)
            return this.warn("複数のセルの貼り付けには対応していません。");
        const area = pasteArea(this.anchor ?? this.at, this.at, matrix, this.size());
        if (!area)
            return this.warn("貼り付け先の大きさを確認してください。一度に貼り付けられるのは1,000セルまでです。");
        const cells = [];
        for (let r = 0; r < area.rows; r++)
            for (let c = 0; c < area.columns; c++) {
                const at = { row: top + r, column: left + c }, cell = this.cell(at);
                if (!cell || cell.locked)
                    return this.warn(address(at) + " は読み取り専用です。範囲は変更していません。");
                const parsed = parseInput(matrix[r % matrix.length][c % matrix[0].length], cell.column);
                if ("error" in parsed)
                    return this.warn(address(at) + " " + parsed.error);
                cells.push({ target: cell.target, value: parsed.value });
            }
        void this.operate({ kind: "paste", cells });
    }
    async operate(operation) {
        if (this.action || !this.sheet || !this.editable || !this.commit())
            return false;
        const id = this.sheet.id, epoch = this.epoch;
        const work = async () => {
            if (!await this.calculations() || epoch !== this.epoch)
                return false;
            const operations = Array.isArray(operation) ? operation : [operation];
            const forward = operations.map(operation => ({ sheet_id: id, operation }));
            const edits = [...(this.host.pending?.() ?? this.edits()), ...forward];
            try {
                const view = await this.host.evaluate(edits);
                if (epoch !== this.epoch)
                    return false;
                if ("rejected" in view) {
                    this.warn(view.rejected);
                    return false;
                }
                this.problem = "";
                if (this.host.record)
                    this.host.record(forward, (view.inverse ?? []).slice(-forward.length), undefined, view.unchanged);
                else
                    this.prefix = [...this.edits(), ...forward];
                this.accepted.clear();
                this.unsynced.clear();
                this.base = view.sheets;
                this.widths.clear();
                this.apply(view.sheets, view.figures);
                if (operations.every(op => op.kind === "paste" || op.kind === "set_width"))
                    this.refresh();
                else
                    this.open(this.active);
                return true;
            }
            catch (error) {
                if (epoch === this.epoch)
                    this.host.failed(error);
                return false;
            }
        };
        const pending = work();
        this.action = pending;
        this.describe();
        this.host.changed();
        try {
            return await pending;
        }
        finally {
            if (this.action === pending) {
                this.action = undefined;
                this.describe();
                this.host.changed();
            }
        }
    }
    /** Show a newly opened or saved file. Saving keeps the place and the scroll position. */
    load(sheets, figures, keep) {
        const selected = this.sheet?.kind === "table" ? this.sheet.rows[this.at.row]?.id : undefined;
        const column = this.at.column;
        this.epoch++;
        this.prefix = [];
        this.action = undefined;
        this.anchor = undefined;
        this.accepted.clear();
        this.unsynced.clear();
        this.queue = [];
        this.editing = undefined;
        this.problem = "";
        this.widths.clear();
        if (!keep) {
            this.active = 0;
            this.places.clear();
        }
        this.base = sheets;
        this.apply(sheets, figures);
        this.open(Math.min(this.active, sheets.length - 1));
        if (keep && selected && this.sheet?.kind === "table") {
            const row = this.sheet.rows.findIndex(r => r.id === selected);
            if (row >= 0)
                this.select({ row, column: Math.min(column, Math.max(0, this.sheet.columns.length - 1)) });
        }
        if (!keep)
            this.scroller.scrollTo(0, 0);
    }
    setEditable(on) { this.editable = on; this.refresh(); }
    focus() { this.editor.focus({ preventScroll: true }); }
    processing() { return !!this.action || this.running || this.queue.length > 0; }
    dirty() { return !!this.prefix.length || !!this.action || !!this.accepted.size || !!this.queue.length || this.unfinished(); }
    edits() { return [...this.prefix, ...this.accepted.values()]; }
    /** Wait for every calculation. False means that the last input was refused. */
    settle() { return this.action ?? this.calculations(); }
    calculations() {
        if (!this.running)
            return Promise.resolve(true);
        return new Promise(resolve => this.waiting.push(resolve));
    }
    unfinished() {
        const cell = this.cell();
        return !!this.editing && !!cell && this.editor.value !== sourceText(cell.value, cell.column);
    }
    get sheet() { return this.sheets[this.active]; }
    get at() { return this.places.get(this.sheet?.id ?? "") ?? { row: 0, column: 0 }; }
    size(sheet = this.sheet) {
        if (!sheet || sheet.kind === "unknown")
            return { rows: 0, columns: 0 };
        if (sheet.kind === "table")
            return { rows: sheet.rows.length, columns: Math.min(sheet.columns.length, MAX_COLUMNS) };
        let { rows, columns } = sheet.grid;
        for (const reference of this.layouts.get(sheet.id)?.keys() ?? []) {
            const at = parseAddress(reference);
            if (at) {
                rows = Math.max(rows, at.row + 1);
                columns = Math.max(columns, at.column + 1);
            }
        }
        return { rows: Math.min(rows, MAX_ROWS), columns: Math.min(columns, MAX_COLUMNS) };
    }
    isFormula(cell) {
        return cell.column ? cell.column.formula !== null || cell.column.type === "formula"
            : cell.value.kind === "text" && cell.value.value.trimStart().startsWith("=");
    }
    cell(at = this.at, sheet = this.sheet) {
        if (!sheet || sheet.kind === "unknown")
            return undefined;
        let cell;
        if (sheet.kind === "table") {
            const row = sheet.rows[at.row], column = sheet.columns[at.column];
            if (!row || !column)
                return undefined;
            cell = { key: [sheet.id, row.id, column.id].join("!"), target: { kind: "table", row_id: row.id, column_id: column.id },
                value: row.cells[column.id] ?? { kind: "empty" }, display: row.display[column.id] ?? blank, column };
            if (this.isFormula(cell))
                cell.locked = "「" + column.name + "」は列の式で計算します。セルごとには書き換えられません。";
            else if (!column.editable)
                cell.locked = "この列の値は書き換えられません。";
        }
        else {
            const reference = address(at), stored = this.layouts.get(sheet.id)?.get(reference);
            cell = { key: sheet.id + "!" + reference, target: { kind: "layout", reference },
                value: stored?.value ?? { kind: "empty" }, display: stored?.display ?? blank, style: stored?.style };
        }
        if (cell.value.kind === "protected")
            cell.locked = "書式や項目を含むセルです。内容はそのまま保持し、ここでは書き換えられません。";
        const pending = this.queue.filter(job => job.key === cell.key).at(-1)?.edit.value ?? this.unsynced.get(cell.key);
        if (pending) {
            cell.value = pending;
            const formula = pending.kind === "text" && this.isFormula(cell);
            cell.display = pending.kind === "empty" ? blank
                : { kind: formula ? "text" : pending.kind, text: formula ? "計算中" : String(pending.value) };
        }
        return cell;
    }
    apply(sheets, figures) {
        this.sheets = sheets;
        this.figures = figures;
        this.layouts = new Map(sheets.flatMap(s => s.kind === "layout"
            ? [[s.id, new Map(s.cells.map(c => [c.ref.toUpperCase(), c]))]] : []));
        for (const sheet of sheets)
            this.measure(sheet);
    }
    measure(sheet) {
        const size = this.size(sheet), known = this.widths.get(sheet.id);
        const widths = Array.from({ length: size.columns }, (_, c) => known?.[c] ?? (sheet.kind === "table" ? 80 : 88));
        const fit = (c, width, limit = 340) => {
            if (c < widths.length)
                widths[c] = Math.max(widths[c], Math.min(limit, Math.ceil(width) + 22));
        };
        if (sheet.kind === "table") {
            sheet.columns.forEach((column, c) => {
                fit(c, textWidth(column.name));
                if (column.formula)
                    fit(c, textWidth(column.formula) * .85, 200);
                for (const v of column.values ?? [])
                    fit(c, textWidth(v) + 12);
                for (const row of sheet.rows)
                    fit(c, textWidth(row.display[column.id]?.text ?? ""));
            });
        }
        else if (sheet.kind === "layout") {
            for (const [reference, cell] of this.layouts.get(sheet.id) ?? []) {
                const at = parseAddress(reference);
                if (!at)
                    continue;
                const width = textWidth(cell.display.text) * (cell.style === "title" ? 1.35 : 1);
                fit(at.column, width, cell.display.kind === "text" && this.spills(at, sheet) ? 150 : 340);
            }
        }
        if (this.host.web) {
            for (let c = 0; c < widths.length; c++) {
                const stored = sheet.kind === "table" ? sheet.columns[c].width_px :
                    sheet.kind === "layout" ? sheet.grid.column_widths_px?.[columnLetters(c)] : undefined;
                if (stored !== undefined)
                    widths[c] = Math.max(24, stored);
            }
        }
        this.widths.set(sheet.id, widths);
    }
    /** Text runs over the empty cells on its right. Cells are never merged. */
    spills(at, sheet = this.sheet) {
        return sheet?.kind === "layout" && (this.cell({ row: at.row, column: at.column + 1 }, sheet)?.display.text ?? "") === "";
    }
    open(index) {
        this.active = Math.max(0, index);
        this.anchor = undefined;
        const sheet = this.sheet;
        this.tabColumn = undefined;
        this.tabs.replaceChildren(...this.sheets.map((s, i) => {
            const button = element("button", s.name);
            button.type = "button";
            button.id = "sheet-" + s.id;
            if (i === this.active)
                button.setAttribute("aria-current", "page");
            button.addEventListener("click", () => {
                if (i === this.active || !this.commit())
                    return;
                this.open(i);
                this.scroller.scrollTo(0, 0);
                this.reveal();
                this.focus();
            });
            return button;
        }));
        const size = this.size();
        if (sheet)
            this.places.set(sheet.id, moveBy(this.at, 0, 0, { rows: Math.max(1, size.rows), columns: Math.max(1, size.columns) }));
        this.scroller.hidden = !sheet || sheet.kind === "unknown";
        const declared = sheet?.kind === "table" ? sheet.columns.length : sheet?.kind === "layout" ? sheet.grid.columns : 0;
        this.notice.textContent = !sheet ? "シートがありません。" : sheet.kind === "unknown" ? "未対応のシート種別 · " + sheet.source_kind + "。内容は保存時もそのまま保持します。"
            : !size.rows ? "行がありません。" : declared > size.columns ? "全" + declared + "列のうち先頭" + size.columns + "列を表示しています。" : "";
        this.notice.hidden = !this.notice.textContent;
        this.refresh();
    }
    refresh() {
        this.drawHead();
        this.drawBody(true);
        this.drawFigures();
        this.describe();
    }
    get headHeight() { return LETTERS + (this.sheet?.kind === "table" ? NAMES : 0); }
    drawHead() {
        const sheet = this.sheet, size = this.size();
        const widths = this.widths.get(sheet?.id ?? "") ?? [];
        this.columns.replaceChildren(...[ROW_HEADER, ...widths].map(width => {
            const col = element("col");
            col.style.width = width + "px";
            return col;
        }));
        const total = ROW_HEADER + widths.reduce((a, b) => a + b, 0);
        this.table.style.width = this.canvas.style.width = total + "px";
        this.table.setAttribute("aria-label", sheet?.name ?? "");
        this.table.setAttribute("aria-rowcount", String(size.rows + (sheet?.kind === "table" ? 2 : 1)));
        this.table.setAttribute("aria-colcount", String(size.columns + 1));
        const letters = element("tr", undefined, "letters");
        letters.append(element("th"));
        for (let c = 0; c < size.columns; c++) {
            const th = element("th", columnLetters(c));
            th.scope = "col";
            th.dataset.column = String(c);
            letters.append(th);
        }
        this.head.replaceChildren(letters);
        if (sheet?.kind !== "table")
            return;
        const names = element("tr", undefined, "names");
        names.append(element("th"));
        sheet.columns.slice(0, size.columns).forEach(column => {
            const th = element("th", column.name);
            th.scope = "col";
            const detail = column.formula ?? (column.currency && column.currency !== "JPY" ? column.currency + "（最小単位）" : null);
            if (detail) {
                const small = element("small", detail);
                small.title = detail;
                th.append(small);
            }
            names.append(th);
        });
        this.head.append(names);
    }
    drawn = "";
    drawBody(force = false) {
        const size = this.size(), at = this.at;
        // Small forms stay in the accessibility tree when the toolbar or the formula
        // bar consumes a line. Large sheets still render only the rows near the viewport.
        const small = this.host.web && size.rows <= 40 && size.rows * size.columns <= 1000;
        const first = small ? 0 : Math.max(0, Math.floor(this.scroller.scrollTop / ROW) - OVERSCAN);
        const last = small ? size.rows : Math.min(size.rows, Math.ceil((this.scroller.scrollTop + this.scroller.clientHeight) / ROW) + OVERSCAN);
        const range = first + ":" + last;
        if (!force && range === this.drawn)
            return;
        this.drawn = range;
        const spacer = (rows) => {
            if (rows <= 0)
                return [];
            const tr = element("tr", undefined, "spacer"), td = element("td");
            tr.setAttribute("aria-hidden", "true");
            td.colSpan = size.columns + 1;
            td.style.height = rows * ROW + "px";
            tr.append(td);
            return [tr];
        };
        const rows = [];
        for (let r = first; r < last; r++) {
            const tr = element("tr"), heading = element("th", String(r + 1));
            tr.dataset.row = heading.dataset.row = String(r);
            tr.setAttribute("aria-rowindex", String(r + (this.sheet?.kind === "table" ? 3 : 2)));
            heading.scope = "row";
            tr.append(heading);
            for (let c = 0; c < size.columns; c++) {
                const td = element("td"), cell = this.cell({ row: r, column: c });
                td.dataset.column = String(c);
                td.setAttribute("role", "gridcell");
                if (cell) {
                    const { display } = cell;
                    td.textContent = display.text;
                    td.dataset.kind = display.kind;
                    if (display.detail)
                        td.title = display.detail;
                    if (cell.style === "title")
                        td.classList.add("title");
                    if (cell.column && choices(cell.column))
                        td.classList.add("choice");
                    if (this.accepted.has(cell.key) || this.queue.some(job => job.key === cell.key))
                        td.dataset.changed = "";
                    if (cell.locked || !this.editable)
                        td.setAttribute("aria-readonly", "true");
                    if (this.isFormula(cell))
                        td.dataset.formula = "";
                    if (display.text && display.kind === "text" && this.spills({ row: r, column: c }))
                        td.classList.add("spill");
                }
                tr.append(td);
            }
            rows.push(tr);
        }
        this.body.replaceChildren(...spacer(first), ...rows, ...spacer(size.rows - last));
        this.canvas.style.height = this.headHeight + size.rows * ROW + 1 + "px";
        this.mark(at);
    }
    mark(at) {
        this.table.querySelectorAll("[aria-selected], .current").forEach(node => {
            node.removeAttribute("aria-selected");
            node.classList.remove("current");
        });
        const { top, bottom, left, right } = this.region();
        this.table.toggleAttribute("data-range", top !== bottom || left !== right);
        for (const tr of this.body.querySelectorAll("tr[data-row]")) {
            const row = Number(tr.dataset.row);
            if (row < top || row > bottom)
                continue;
            for (const td of tr.querySelectorAll("td[data-column]")) {
                const col = Number(td.dataset.column);
                if (col >= left && col <= right)
                    td.setAttribute("aria-selected", "true");
            }
        }
        this.body.querySelector('th[data-row="' + at.row + '"]')?.classList.add("current");
        this.head.querySelector('th[data-column="' + at.column + '"]')?.classList.add("current");
        this.place();
    }
    drawFigures() {
        const entries = this.figures.flatMap(figure => {
            const index = this.sheets.findIndex(s => s.id === figure.sheet_id), at = parseAddress(figure.ref);
            const cell = at && this.cell(at, this.sheets[index]);
            if (!at || !cell || !["number", "error", "blank"].includes(cell.display.kind))
                return [];
            const group = element("div"), value = element("dd"), jump = element("button", cell.display.text);
            jump.type = "button";
            jump.title = cell.display.detail ?? this.sheets[index].name + " " + figure.ref + " を表示";
            jump.dataset.kind = cell.display.kind;
            jump.addEventListener("click", () => {
                if (!this.commit())
                    return;
                this.open(index);
                this.select(at);
                this.focus();
            });
            value.append(jump);
            group.append(element("dt", figure.name), value);
            return [group];
        });
        this.strip.replaceChildren(...entries);
        this.strip.hidden = !entries.length;
    }
    /** Update the address, formula bar, reason line and the hidden editor for the selection. */
    describe() {
        const cell = this.cell(), at = this.at;
        this.element.toggleAttribute("data-stale", !!this.unsynced.size);
        const region = this.region();
        const first = address({ row: region.top, column: region.left }), last = address({ row: region.bottom, column: region.right });
        this.name.textContent = cell ? first === last ? first : first + ":" + last : "";
        this.tools.hidden = !this.host.web || !this.editable || this.sheet?.kind === "unknown" || !this.sheet;
        this.tools.querySelectorAll("button,input,select").forEach(e => e.disabled = !!this.action);
        if (this.up && this.down) {
            const s = this.sheet, table = s?.kind === "table";
            this.up.hidden = this.down.hidden = !table;
            this.up.disabled = !!this.action || !table || this.at.row <= 0;
            this.down.disabled = !!this.action || !table || this.at.row + 1 >= s.rows.length;
            const size = this.size();
            if (this.deleteRow)
                this.deleteRow.disabled = !!this.action || !size.rows || s?.kind === "layout" && region.bottom - region.top + 1 >= size.rows;
            if (this.deleteColumn)
                this.deleteColumn.disabled = !!this.action || region.right - region.left + 1 >= size.columns;
        }
        if (document.activeElement !== this.widthInput) {
            const sheet = this.sheet, col = this.at.column;
            const width = sheet?.kind === "table" ? sheet.columns[col]?.width_px : sheet?.kind === "layout" ? sheet.grid.column_widths_px?.[columnLetters(col)] : undefined;
            this.widthInput.value = width === undefined ? "" : String(width);
        }
        const locked = !cell || !!cell.locked || !this.editable || !!this.action;
        this.editor.readOnly = this.bar.readOnly = locked;
        if (!this.editing) {
            this.editor.value = "";
            this.bar.value = !cell ? "" : cell.column && this.isFormula(cell) ? cell.column.formula ?? ""
                : cell.value.kind === "protected" ? cell.display.text : sourceText(cell.value, cell.column);
        }
        const named = cell?.column?.name ?? "";
        const label = cell ? [this.sheet?.name, address(at), named, cell.display.text || "空"].filter(Boolean).join(" ") : "セル";
        this.editor.setAttribute("aria-label", label);
        if (!this.editing)
            this.live.textContent = label;
        const reason = cell?.display.kind === "error" ? "計算できません: " + (cell.display.detail ?? cell.display.text) : "";
        const stale = this.unsynced.size ? "再計算できていません。表示中の計算結果は変更前の値です。" : "";
        const shortcut = this.host.web ? hint + "　Shift＋矢印で範囲選択" : hint;
        this.note.textContent = this.problem || stale || reason || (this.editable ? (cell?.display.kind === "blank" && cell.display.detail) || (cell?.locked ?? shortcut) : "閲覧モードです。編集するには「編集」を選んでください。");
        this.note.toggleAttribute("data-error", !!(this.problem || stale || reason));
        this.editor.setAttribute("aria-invalid", String(!!this.editing && !!this.problem));
        this.place();
    }
    warn(message) { this.problem = message; this.describe(); this.live.textContent = message; }
    place() {
        const at = this.at, widths = this.widths.get(this.sheet?.id ?? "") ?? [];
        const left = ROW_HEADER + widths.slice(0, at.column).reduce((a, b) => a + b, 0), top = this.headHeight + at.row * ROW;
        const width = widths[at.column] ?? 0, text = this.editor.value;
        const room = Math.max(width, this.scroller.clientWidth - (left - this.scroller.scrollLeft) - 18);
        this.editor.toggleAttribute("data-editing", !!this.editing);
        this.editor.style.left = this.options.style.left = left + "px";
        this.editor.style.top = top + "px";
        this.editor.style.width = (this.editing ? Math.min(room, Math.max(width, textWidth(text) + 30)) : width) + "px";
        const height = this.editing ? Math.max(ROW, text.split("\n").length * 21 + 7) : ROW;
        this.editor.style.height = height + "px";
        this.options.style.top = top + height + "px";
        this.options.style.minWidth = width + "px";
    }
    reveal() {
        const at = this.at, box = this.scroller, widths = this.widths.get(this.sheet?.id ?? "") ?? [];
        const left = widths.slice(0, at.column).reduce((a, b) => a + b, 0), right = ROW_HEADER + left + (widths[at.column] ?? 0);
        const top = at.row * ROW, bottom = this.headHeight + top + ROW;
        // clientHeight rounds to an integer. Leave a pixel at the end of the
        // canvas so that the last row is fully visible at fractional CSS sizes.
        const visibleHeight = Math.min(box.clientHeight, Math.floor(box.getBoundingClientRect().height));
        if (top < box.scrollTop)
            box.scrollTop = top;
        else if (bottom > box.scrollTop + visibleHeight)
            box.scrollTop = bottom - visibleHeight;
        if (left < box.scrollLeft)
            box.scrollLeft = left;
        else if (right > box.scrollLeft + box.clientWidth)
            box.scrollLeft = Math.min(left, right - box.clientWidth);
        this.drawBody();
    }
    select(at, extend = false) {
        if (!this.sheet || this.action)
            return;
        this.anchor = extend ? this.anchor ?? this.at : at;
        this.places.set(this.sheet.id, at);
        this.problem = "";
        this.reveal();
        this.mark(at);
        this.describe();
    }
    press(event) {
        const td = event.target.closest("td"), row = td?.closest("tr")?.dataset.row;
        if (event.button !== 0 || this.action)
            return;
        this.dragging = this.host.web;
        event.preventDefault();
        if (!td || row === undefined || td.dataset.column === undefined)
            return this.focus();
        const at = { row: Number(row), column: Number(td.dataset.column) };
        const again = !this.editing && at.row === this.at.row && at.column === this.at.column;
        if (!this.commit())
            return this.focus();
        this.tabColumn = undefined;
        if (!again || event.shiftKey || !this.editing)
            this.select(at, this.host.web && event.shiftKey);
        this.focus();
        if (again && event.detail === 1 && choices(this.cell()?.column))
            this.begin("caret");
    }
    begin(mode, text, from) {
        const cell = this.cell();
        if (!cell || this.action)
            return;
        if (cell.locked || !this.editable)
            return this.warn(cell.locked ?? "閲覧モードです。編集するには「編集」を選んでください。");
        this.editing = mode;
        this.problem = "";
        this.choice = -1;
        this.typed(text ?? sourceText(cell.value, cell.column), from);
        if (from !== this.bar) {
            this.focus();
            if (text === undefined)
                this.editor.setSelectionRange(this.editor.value.length, this.editor.value.length);
        }
    }
    typed(text, from) {
        for (const field of [this.editor, this.bar])
            if (field !== from && field.value !== text)
                field.value = text;
        this.problem = "";
        if (from)
            this.choice = -1;
        this.describe();
        this.drawOptions();
        this.host.changed();
    }
    drawOptions() {
        const cell = this.cell(), values = this.editing ? choices(cell?.column) : undefined;
        this.options.hidden = !values?.length;
        if (!values)
            return;
        const current = this.editor.value;
        this.options.replaceChildren(...values.map(value => {
            const item = element("li", value);
            item.setAttribute("role", "option");
            item.setAttribute("aria-selected", String(value === current));
            return item;
        }));
    }
    cancel() {
        this.editing = undefined;
        this.problem = "";
        this.drawOptions();
        this.describe();
        this.host.changed();
    }
    /** Take the typed text. False keeps the editor open and shows the reason. */
    commit() {
        const cell = this.cell(), sheet = this.sheet;
        if (this.composing)
            return false;
        if (!this.editing || !cell || !sheet)
            return true;
        if (!this.unfinished()) {
            this.cancel();
            return true;
        }
        const parsed = parseInput(this.editor.value, cell.column);
        if ("error" in parsed) {
            this.warn(parsed.error);
            this.focus();
            return false;
        }
        this.editing = undefined;
        this.drawOptions();
        if (sameValue(parsed.value, cell.value)) {
            this.cancel();
            return true;
        }
        this.store(cell, parsed.value);
        return true;
    }
    store(cell, value) {
        const sheet = this.sheet, original = this.original(cell.target, sheet.id);
        this.queue.push({ key: cell.key, sheet: this.active, at: this.at,
            old: { sheet_id: sheet.id, target: cell.target, value: cell.value },
            edit: { sheet_id: sheet.id, target: cell.target, value }, reset: sameValue(original, value) });
        this.refresh();
        this.host.changed();
        void this.pump();
    }
    original(target, id) {
        const sheet = this.base.find(s => s.id === id);
        const value = sheet?.kind === "table" && target.kind === "table"
            ? sheet.rows.find(r => r.id === target.row_id)?.cells[target.column_id]
            : sheet?.kind === "layout" && target.kind === "layout"
                ? sheet.cells.find(c => c.ref.toUpperCase() === target.reference)?.value : undefined;
        return value ?? { kind: "empty" };
    }
    /** Calculate one input at a time, so that a refused value never takes others with it. */
    async pump() {
        if (this.running)
            return;
        this.running = true;
        this.refused = false;
        while (this.queue.length) {
            const job = this.queue[0], epoch = this.epoch, next = new Map(this.accepted);
            if (job.reset)
                next.delete(job.key);
            else
                next.set(job.key, job.edit);
            let result;
            try {
                result = await this.host.evaluate(this.host.pending ? [...this.host.pending(), job.edit] : [...this.prefix, ...next.values()]);
            }
            catch (error) {
                if (epoch === this.epoch)
                    this.host.failed(error);
            }
            if (epoch !== this.epoch)
                continue;
            this.queue.shift();
            if (result && "rejected" in result) {
                this.refused = true;
                if (!this.editing) {
                    this.open(job.sheet);
                    this.select(job.at);
                }
                this.refresh();
                this.warn(this.sheets[job.sheet].name + " " + address(job.at) + " の入力は反映していません。" + result.rejected);
            }
            else {
                if (this.host.record)
                    this.host.record([job.edit], result?.inverse?.slice(-1) ?? [], job.old, result?.unchanged);
                else
                    this.accepted = next;
                if (result) {
                    this.unsynced.clear();
                    this.apply(result.sheets, result.figures);
                }
                else
                    this.unsynced.set(job.key, job.edit.value);
                this.refresh();
            }
            this.host.changed();
        }
        this.running = false;
        this.host.changed();
        for (const resolve of this.waiting.splice(0))
            resolve(!this.refused);
    }
    step(event) {
        const size = this.size();
        if (event.key === "Tab") {
            const column = this.tabColumn ?? this.at.column, next = tabFrom(this.at, event.shiftKey, size);
            if (next)
                this.select(next);
            this.tabColumn = column;
        }
        else {
            // Enter after a run of Tabs starts the next row below the first cell.
            const start = { row: this.at.row, column: this.tabColumn ?? this.at.column };
            this.tabColumn = undefined;
            this.select(moveBy(start, event.shiftKey ? -1 : 1, 0, size));
        }
    }
    key(event) {
        // The key that confirms a kana conversion belongs to the input method.
        if (event.isComposing || event.keyCode === 229)
            return;
        const { key } = event, size = this.size(), control = event.ctrlKey || event.metaKey;
        const arrows = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
        const arrow = arrows[key];
        if (this.editing) {
            if (key === "Escape") {
                event.preventDefault();
                this.cancel();
            }
            else if (key === "Enter" && event.altKey) {
                event.preventDefault();
                this.editor.setRangeText("\n", this.editor.selectionStart, this.editor.selectionEnd, "end");
                this.typed(this.editor.value, this.editor);
            }
            else if (key === "Enter" || key === "Tab") {
                event.preventDefault();
                if (this.commit())
                    this.step(event);
            }
            else if (key === "F2") {
                event.preventDefault();
                this.editing = this.editing === "type" ? "caret" : "type";
            }
            else if (arrow && arrow[0] && !this.options.hidden) {
                event.preventDefault();
                const values = choices(this.cell()?.column);
                const current = this.choice < 0 ? values.indexOf(this.editor.value) : this.choice;
                this.choice = Math.max(0, Math.min(values.length - 1, current + arrow[0]));
                this.typed(values[this.choice]);
            }
            else if (arrow && this.editing === "type" && !control && !event.shiftKey && !/^[=＝]/.test(this.editor.value)) {
                event.preventDefault();
                if (this.commit()) {
                    this.tabColumn = undefined;
                    this.select(moveBy(this.at, arrow[0], arrow[1], size));
                }
            }
            return;
        }
        if (!size.rows || !size.columns)
            return;
        const page = Math.max(1, Math.floor((this.scroller.clientHeight - this.headHeight) / ROW) - 1);
        let next;
        if (arrow)
            next = control ? { row: arrow[0] ? (arrow[0] < 0 ? 0 : size.rows - 1) : this.at.row,
                column: arrow[1] ? (arrow[1] < 0 ? 0 : size.columns - 1) : this.at.column } : moveBy(this.at, arrow[0], arrow[1], size);
        else if (key === "Home")
            next = { row: control ? 0 : this.at.row, column: 0 };
        else if (key === "End")
            next = { row: control ? size.rows - 1 : this.at.row, column: size.columns - 1 };
        else if (key === "PageDown" || key === "PageUp")
            next = moveBy(this.at, key === "PageDown" ? page : -page, 0, size);
        if (next) {
            event.preventDefault();
            this.tabColumn = undefined;
            this.select(next, this.host.web && event.shiftKey);
        }
        else if (key === "Tab") {
            // The first and last cells let the focus leave, so the grid is not a trap.
            if (!tabFrom(this.at, event.shiftKey, size))
                return;
            event.preventDefault();
            this.step(event);
        }
        else if (key === "Enter") {
            event.preventDefault();
            this.step(event);
        }
        else if (key === "Escape") {
            event.preventDefault();
            this.tabs.querySelector("[aria-current]")?.focus();
        }
        else if (key === "F2") {
            event.preventDefault();
            this.begin("caret");
        }
        else if (key === "Delete" || key === "Backspace") {
            event.preventDefault();
            if (this.host.web && this.anchor && (this.at.row !== this.anchor.row || this.at.column !== this.anchor.column)) {
                this.clearRange();
                return;
            }
            const cell = this.cell();
            if (!cell)
                return;
            if (cell.locked || !this.editable)
                this.begin("type");
            else if (cell.value.kind !== "empty")
                this.store(cell, { kind: "empty" });
        }
        else if (control && /^[zy]$/i.test(key))
            event.preventDefault();
        else if (key.length === 1 && !control && !event.altKey && this.editor.readOnly)
            this.begin("type");
    }
}
