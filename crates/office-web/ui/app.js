import { loadBodyFonts } from "./fonts.js";
import { EditHistory } from "./history.js";
import { newSheetId } from "./grid.js";
import { setupTemplates } from "./templates.js";
import { element, HttpError, nameDialog, request as webRequest, toolNames } from "./dom.js";
import { SigningPanel, signatureField } from "./signing.js";
import { SheetGrid } from "./sheets.js";
import { SlidePresenter } from "./slides.js";
const desktop = window.__TAURI__?.core;
function byId(id) {
    return document.getElementById(id);
}
/** "/files/<name>" when the document belongs to a folder, otherwise empty. */
const base = /^\/files\/[^/]+/.exec(location.pathname)?.[0] ?? "";
let model;
let stored;
const history = new EditHistory();
let activeField;
let selectedBlock;
let blockIndex = 0;
let navigating = false;
let editing = false;
let signing = false;
let leaving = false;
let busy;
const changes = new Map();
const grid = new SheetGrid({
    web: !desktop,
    evaluate: edits => {
        const request = { base_revision: model.revision, edits };
        return desktop ? desktop.invoke("evaluate_document", { selection: model.selection, request })
            : webRequest(base + "/api/evaluate", request);
    },
    pending: desktop ? undefined : () => history.pending(),
    record: desktop ? undefined : (forward, groups, local, unchanged) => {
        const inverse = groups.slice().reverse().flat();
        // A confirmed no-op leaves both the undo and redo positions alone.
        // A local cell edit can still be pending after a network interruption.
        if (inverse.length || (local && !groups.length))
            history.record(forward, history.inputInverse(local, inverse), local);
        if (unchanged)
            history.checkpoint();
        dirty();
    },
    changed: dirty, failed: showError,
});
const hasChanges = () => (desktop ? changes.size > 0 : (activeField?.unsaved() ?? history.dirty)) || grid.dirty();
const undoButton = byId("undo"), redoButton = byId("redo");
byId("history-tools").hidden = !!desktop;
const readButton = byId("read");
const editButton = byId("edit");
const signButton = byId("sign");
const saveButton = byId("save");
const openButton = byId("open-file");
const sampleButton = byId("open-sample");
const status = byId("status");
const paper = byId("document");
const toc = byId("contents");
const receipt = byId("receipt");
const errorBox = byId("error");
const mobile = matchMedia("(max-width: 760px)");
byId("outline").open = !mobile.matches;
const signingBox = byId("signing");
const panel = new SigningPanel({
    request: payload => webRequest(base + "/api/signing", payload),
    displayedHash: () => stored?.content_hash,
    dirty: hasChanges,
    reload: () => {
        if (!busy && (!hasChanges() || confirm("保存していない変更があります。破棄して本文を読み直しますか？")))
            void loadDocument(signing);
    },
    changed: () => { if (model && !editing)
        render();
    else
        placeSigningNotice(); },
    failed: showError,
});
signingBox.append(panel.element);
function placeSigningNotice() {
    const anchor = signing ? panel.element.querySelector(".steps") : byId("edit-hint");
    if (anchor && anchor.nextElementSibling !== panel.notice)
        anchor.after(panel.notice);
}
const isSignature = (b) => b.type === "table" && Array.isArray(b.attrs?.classes) && b.attrs.classes.includes("signature");
const isContract = (view) => view.format === "jmd" && view.blocks.some(isSignature);
function toolOf(view) {
    return isContract(view) ? "contract" : { jmd: "document", jsheet: "sheet", jslide: "slides" }[view.format];
}
function key(id, path, part) {
    return [id, ...path, part].join("-");
}
function current(id, path, part, original = "") {
    return changes.get(key(id, path, part))?.text ?? original;
}
function controls() {
    byId("history-tools").setAttribute("aria-busy", String(!!busy || navigating || grid.processing()));
    signingBox.inert = !!busy;
    openButton.disabled = sampleButton.disabled = !!busy;
    readButton.disabled = editButton.disabled = signButton.disabled = saveButton.disabled = !!busy || !model;
    readButton.setAttribute("aria-pressed", String(!editing && !signing));
    signButton.setAttribute("aria-pressed", String(signing));
    editButton.setAttribute("aria-pressed", String(editing));
    undoButton.disabled = !!busy || navigating || (!history.canUndo && !activeField?.dirty() && !grid.dirty());
    redoButton.disabled = !!busy || navigating || !history.canRedo;
    const unsaved = hasChanges();
    if (unsaved)
        status.dataset.state = "dirty";
    else
        delete status.dataset.state;
    status.textContent = busy === "open" ? "読み込み中…" : busy === "save" ? "保存中…" :
        !model ? "「開く」で文書を、または「見積書サンプル」を選んでください" : unsaved ? "未保存の変更あり" : "保存済み";
}
function dirty() { receipt.hidden = true; panel.edited(); controls(); }
function input(id, path, part, original, label) {
    return textField(key(id, path, part), original, label, text => ({ block_id: id, inline_path: path, part, text }));
}
function textField(address, original, label, edit) {
    const fragment = document.createDocumentFragment();
    const field = element("textarea");
    field.id = "edit-" + address;
    field.value = changes.get(address)?.text ?? original;
    field.rows = Math.min(7, Math.max(1, field.value.split("\n").length, Math.ceil(field.value.length / 32)));
    field.toggleAttribute("data-changed", changes.has(address));
    const caption = element("label", label);
    caption.htmlFor = field.id;
    let initial = field.value, composing = false;
    const session = { dirty: () => field.value !== initial,
        unsaved: () => field.value === initial ? history.dirty : history.dirtyWithText(edit(field.value), edit(initial)),
        finish: () => {
            if (composing)
                return false;
            if (activeField !== session)
                return true;
            activeField = undefined;
            if (field.value !== initial) {
                const back = edit(initial);
                history.record([edit(field.value)], [back], back);
                initial = field.value;
            }
            dirty();
            return true;
        } };
    if (!desktop) {
        field.addEventListener("focus", () => { initial = field.value; activeField = session; });
        field.addEventListener("compositionstart", () => { composing = true; });
        field.addEventListener("compositionend", () => { composing = false; if (document.activeElement !== field)
            session.finish(); });
        field.addEventListener("blur", () => session.finish());
        field.addEventListener("keydown", event => {
            if (event.key === "Enter" && !event.shiftKey && !event.isComposing && !composing) {
                event.preventDefault();
                field.blur();
            }
        });
    }
    field.addEventListener("input", () => {
        if (field.value === original)
            changes.delete(address);
        else
            changes.set(address, edit(field.value));
        field.toggleAttribute("data-changed", changes.has(address));
        dirty();
    });
    fragment.append(caption, field);
    return fragment;
}
function textOf(inlines, id, parents = []) {
    return inlines.map((i, n) => {
        const path = [...parents, n];
        switch (i.t) {
            case "text": return current(id, path, "text", i.text);
            case "ruby": return current(id, path, "ruby_base", i.base);
            case "link": return textOf(i.content ?? [], id, path);
            case "break": return " ";
            default: return i.alt ?? i.target ?? i.name ?? i.markdown ?? "";
        }
    }).join("");
}
const markTags = new Map([
    ["bold", "strong"], ["italic", "em"], ["underline", "u"], ["strike", "s"],
    ["code", "code"], ["emphasis", "span"],
]);
function marked(node, marks = []) {
    for (const mark of [...marks].reverse()) {
        const tag = markTags.get(mark);
        if (!tag)
            continue;
        const wrap = element(tag);
        if (mark === "emphasis")
            wrap.className = "mark-emphasis";
        wrap.append(node);
        node = wrap;
    }
    return node;
}
function inlineNodes(inlines, id, label, parents = []) {
    const result = document.createDocumentFragment();
    inlines.forEach((i, n) => {
        const path = [...parents, n];
        const fieldLabel = label && (inlines.length === 1 ? label : label + "（" + (n + 1) + "）");
        let node;
        switch (i.t) {
            case "text":
                node = fieldLabel ? input(id, path, "text", i.text ?? "", fieldLabel)
                    : document.createTextNode(current(id, path, "text", i.text));
                break;
            case "ruby": {
                if (fieldLabel) {
                    result.append(input(id, path, "ruby_base", i.base ?? "", fieldLabel + " 親文字"), input(id, path, "ruby_reading", i.ruby ?? "", fieldLabel + " ふりがな"));
                    return;
                }
                const ruby = element("ruby", current(id, path, "ruby_base", i.base));
                ruby.append(element("rt", current(id, path, "ruby_reading", i.ruby)));
                node = ruby;
                break;
            }
            case "link": {
                const content = inlineNodes(i.content ?? [], id, fieldLabel && fieldLabel + " リンクの表示名", path);
                if (fieldLabel || !i.href || !/^(https?:\/\/|mailto:|#)/i.test(i.href)) {
                    node = content;
                    break;
                }
                const anchor = element("a");
                anchor.href = i.href;
                anchor.rel = "noreferrer";
                anchor.append(content);
                node = anchor;
                break;
            }
            case "break":
                node = element("br");
                break;
            case "footnote": {
                const note = element("a", "注 " + i.name);
                note.href = "#note-" + encodeURIComponent(i.name ?? "");
                const sup = element("sup");
                sup.append(note);
                node = sup;
                break;
            }
            case "image":
                node = element("span", i.alt || "画像", "inline-token");
                break;
            case "ref":
                node = element("span", i.target, "inline-token");
                break;
            case "field":
                node = element("span", i.name, "inline-token");
                break;
            default: node = element("code", i.markdown ?? i.t, "inline-token");
        }
        result.append(fieldLabel ? node : marked(node, i.marks));
    });
    return result;
}
function hasEditableText(items) {
    return items.some(i => i.t === "text" || i.t === "ruby" || (i.t === "link" && hasEditableText(i.content ?? [])));
}
function outlineEntry(label, target, nested = false) {
    const entry = element("a", label, nested ? "subheading" : "");
    entry.href = "#" + target;
    entry.addEventListener("click", () => {
        toc.querySelector("[aria-current]")?.removeAttribute("aria-current");
        entry.setAttribute("aria-current", "location");
    });
    toc.append(entry);
}
// FORMAT_SPEC 1.8, also checked by office-file.json (assetEmbedAttrs).
const assetPath = /^assets\/[0-7][0-9A-HJKMNP-TV-Z]{25}(?:\.[^.\/\\?#\s\u0000-\u001f\u007f-\u009f]+)+(?![\s\S])/;
function blockNode(b, inItem = false, editable = editing) {
    const a = b.attrs ?? {};
    const contents = b.content ?? [];
    const children = b.children ?? [];
    const caption = (name) => element("span", name, "block-label");
    let root;
    switch (b.type) {
        case "heading":
        case "paragraph": {
            const heading = b.type === "heading";
            const runs = hasEditableText(contents) ? contents : [...contents, { t: "text", text: "" }];
            const level = Math.min(6, Math.max(1, Number(a.level) || 1));
            if (editable) {
                root = element("div", undefined, "edit-block");
                const label = heading ? "見出し " + level : inItem ? "箇条書きの本文" : "段落の本文";
                root.append(inlineNodes(runs, b.id, label));
            }
            else {
                const depth = level + (model?.format === "jslide" ? 2 : 1);
                root = heading ? document.createElement("h" + Math.min(6, depth)) : element("p");
                if (heading) {
                    root.className = "body-heading";
                    if (depth > 6)
                        root.setAttribute("aria-level", String(depth));
                }
                root.append(inlineNodes(runs, b.id));
            }
            if (heading && model?.format === "jmd") {
                outlineEntry(textOf(runs, b.id) || "見出し", "b-" + b.id, level > 1);
            }
            break;
        }
        case "list": {
            const list = a.ordered === true ? element("ol") : element("ul");
            if (list instanceof HTMLOListElement && typeof a.start === "number")
                list.start = a.start;
            list.append(...children.map(c => blockNode(c, false, editable)));
            root = list;
            break;
        }
        case "list_item":
            root = element("li");
            if (children.length)
                root.append(...children.map(c => blockNode(c, true, editable)));
            else
                root.append(inlineNodes([{ t: "text", text: "" }], b.id, editable ? "箇条書きの本文" : undefined));
            break;
        case "table": {
            if (!editable && (desktop || model?.format === "jmd") && isSignature(b)) {
                const rows = children.map(row => (row.children ?? []).map(cell => textOf(cell.content ?? [], cell.id)));
                root = signatureField(rows[0] ?? [], rows.slice(1), panel.displayedRecord, hasChanges());
                break;
            }
            root = element("div", undefined, "table-wrap");
            const table = element("table");
            if (typeof a.caption === "string")
                table.append(element("caption", a.caption));
            const head = table.createTHead(), body = table.createTBody();
            const align = Array.isArray(a.alignment) ? a.alignment : [];
            for (const row of children) {
                const isHeader = row.attrs?.header === true;
                const tr = (isHeader ? head : body).insertRow();
                (row.children ?? []).forEach((cell, n) => {
                    const td = isHeader ? element("th") : element("td");
                    if (isHeader)
                        td.scope = "col";
                    if (align[n] === "right" || align[n] === "center")
                        td.className = "align-" + align[n];
                    const content = cell.content ?? [];
                    const nested = cell.children ?? [];
                    if (editable && cell.type === "table_cell" && (content.length || !nested.length)) {
                        const runs = hasEditableText(content) ? content : [...content, { t: "text", text: "" }];
                        td.append(inlineNodes(runs, cell.id, "表のセル " + (tr.rowIndex + 1) + " 行 " + (n + 1) + " 列"));
                    }
                    else {
                        td.append(inlineNodes(content, cell.id));
                    }
                    if (model?.format === "jslide")
                        td.append(...nested.map(child => blockNode(child, false, editable)));
                    tr.append(td);
                });
            }
            root.append(table);
            break;
        }
        case "quote":
            root = element("blockquote");
            root.append(...children.map(c => blockNode(c, false, editable)));
            break;
        case "callout":
            root = element("aside", undefined, "callout");
            root.dataset.kind = typeof a.kind === "string" ? a.kind : "note";
            root.append(caption(a.kind === "decision" ? "決定事項" : a.kind === "warning" ? "⚠ 注意" : "補足"), ...children.map(c => blockNode(c, false, editable)));
            break;
        case "code":
            root = element("pre");
            root.append(element("code", textOf(contents, b.id)));
            break;
        case "divider":
            root = element("hr");
            break;
        case "image": {
            const data = model?.format === "jslide" && typeof a.src === "string" ? model.images[a.src] : undefined;
            if (data) {
                const picture = element("img");
                picture.alt = String(a.alt ?? a.caption ?? "画像");
                picture.className = "slide-image";
                picture.onload = () => picture.style.setProperty("--image-width", String(picture.naturalWidth));
                picture.src = data;
                root = picture;
                break;
            }
            root = element("div", undefined, "protected");
            root.append(caption("画像"), String(a.caption ?? a.alt ?? a.view ?? a.source ?? ""));
            break;
        }
        case "footnote": {
            root = element("aside", undefined, "footnote");
            const name = String(a.name ?? "");
            const note = caption("注 " + name);
            note.id = "note-" + name;
            root.append(note, ...children.map(c => blockNode(c, false, editable)));
            break;
        }
        case "embed":
            if (typeof a.source === "string" && assetPath.test(a.source)
                && (a.caption === undefined || typeof a.caption === "string")
                && Object.keys(a).every(key => key === "source" || key === "caption")) {
                root = element("div", undefined, "protected");
                root.append(caption("埋め込み"), a.caption ?? a.source);
                break;
            }
        // Keep older embed payloads behind the same placeholder as unknown blocks.
        default:
            root = element("details", undefined, "protected");
            root.append(element("summary", "原文を保持 · " + b.type), element("pre", b.markdown ?? b.type));
    }
    root.id = "b-" + b.id;
    return root;
}
function slideSection(slide, i, print = false) {
    const editable = editing && !print;
    const root = element("section", undefined, "slide-section");
    root.id = "slide-" + slide.id;
    const titleKey = root.id + "-title", notesKey = root.id + "-notes";
    const title = changes.get(titleKey)?.text ?? slide.title ?? "";
    const heading = (i + 1) + ". " + (title || "無題のスライド");
    if (!print)
        outlineEntry(heading, root.id);
    root.append(element("h2", heading), element("p", slide.layout + (slide.hidden ? " · 非表示" : ""), "section-meta"));
    if (editable)
        root.append(textField(titleKey, slide.title ?? "", "スライド " + (i + 1) + " のタイトル", text => ({ slide_id: slide.id, field: "title", text })));
    const roles = { title: "タイトル", subtitle: "副題", body: "本文" };
    for (const group of slide.blocks) {
        const region = element("div", undefined, "slide-role");
        region.append(element("span", Object.hasOwn(roles, group.role) ? roles[group.role] : group.role, "block-label"), ...group.items.map(b => blockNode(b, false, editable)));
        root.append(region);
    }
    const notes = changes.get(notesKey)?.text ?? slide.notes;
    if (editable || notes || slide.notes_blocks?.length) {
        const detail = element("details", undefined, "speaker-notes");
        detail.open = editable || print;
        detail.append(element("summary", "発表者ノート"));
        if (editable)
            detail.append(textField(notesKey, slide.notes, "スライド " + (i + 1) + " のノート", text => ({ slide_id: slide.id, field: "notes", text })));
        else if (notes)
            detail.append(element("p", notes));
        detail.append(...(slide.notes_blocks ?? []).map(b => blockNode(b, false, editable)));
        root.append(detail);
    }
    return root;
}
const presenter = new SlidePresenter({
    change: (action, slide, index) => {
        if (model?.format !== "jslide")
            return;
        let op, id = slide.id, next = index;
        if (action === "add") {
            id = newSheetId();
            next++;
            op = { op: "insert_slide", index: next, id, body_id: newSheetId() };
        }
        else if (action === "delete") {
            next = Math.max(0, index - 1);
            id = index ? model.slides[next]?.id : model.slides[1]?.id;
            op = { op: "delete_slide", id: slide.id };
        }
        else {
            next += action === "up" ? -1 : 1;
            op = { op: "move_slide", id, to: next };
        }
        void structure(op, () => presenter.prefer(id, next));
    },
    block: (block, editable) => blockNode(block, false, editable),
    text: (slide, field) => changes.get("slide-" + slide.id + "-" + field)?.text ?? slide[field] ?? "",
    field: (slide, field, label) => textField("slide-" + slide.id + "-" + field, slide[field] ?? "", label, text => ({ slide_id: slide.id, field, text })),
}, toc, byId("blocks"), mobile);
mobile.addEventListener("change", () => {
    if (!desktop && model?.format === "jslide") {
        byId("outline").open = !mobile.matches;
        render();
    }
});
// Browser printing still includes the complete deck. The file menu exports via /api/pdf.
window.addEventListener("beforeprint", () => {
    if (desktop || model?.format !== "jslide" || paper.querySelector(".deck-print"))
        return;
    const copy = element("div", undefined, "deck-print");
    copy.append(...model.slides.map((slide, i) => slideSection(slide, i, true)));
    copy.querySelectorAll("[id]").forEach(node => node.removeAttribute("id"));
    paper.append(copy);
});
window.addEventListener("afterprint", () => paper.querySelector(".deck-print")?.remove());
function finishField() { return activeField?.finish() ?? true; }
function pendingEdits() { return desktop ? [...changes.values(), ...grid.edits()] : history.pending(); }
function renderTitle() {
    const owner = byId("title");
    if (!model || owner.querySelector("input"))
        return;
    if (desktop) {
        owner.textContent = model.header.title;
        return;
    }
    const open = element("button", model.header.title, "title-edit");
    open.type = "button";
    open.setAttribute("aria-label", "題名を変更");
    open.onclick = () => {
        if (!model || busy || navigating || !finishField())
            return;
        errorBox.hidden = true;
        const original = model.header.title, field = element("input");
        field.value = original;
        field.setAttribute("aria-label", "文書の題名");
        let composing = false, done = false;
        const finish = (cancel = false) => {
            if (composing)
                return false;
            if (done)
                return true;
            done = true;
            activeField = undefined;
            const title = field.value.trim();
            if (!cancel && (!title || [...title].length > 200))
                showError("題名は1〜200文字で入力してください。");
            else if (!cancel && title !== original) {
                const back = { op: "set_title", title: original };
                history.record([{ op: "set_title", title }], [back], back);
                model = { ...model, header: { ...model.header, title } };
                document.title = title + " ｜ " + toolNames[toolOf(model)];
            }
            owner.replaceChildren();
            renderTitle();
            dirty();
            return true;
        };
        activeField = { dirty: () => field.value.trim() !== original, finish: () => finish(),
            unsaved: () => field.value.trim() === original ? history.dirty :
                history.dirtyWithText({ op: "set_title", title: field.value.trim() }, { op: "set_title", title: original }) };
        field.oninput = dirty;
        field.addEventListener("compositionstart", () => { composing = true; });
        field.addEventListener("compositionend", () => { composing = false; if (document.activeElement !== field)
            finish(); });
        field.onblur = () => { finish(); };
        field.onkeydown = e => {
            if (e.isComposing || composing)
                return;
            if (e.key === "Escape" || e.key === "Enter") {
                e.preventDefault();
                finish(e.key === "Escape");
                owner.querySelector("button")?.focus();
            }
        };
        owner.replaceChildren(field);
        field.focus();
        field.select();
    };
    owner.replaceChildren(open);
}
function documentTools(blocks, wrapper, i) {
    const area = byId("blocks");
    for (const selected of area.querySelectorAll(".selected-block"))
        selected.classList.remove("selected-block");
    area.querySelector(".block-tools")?.remove();
    selectedBlock = blocks[i].id;
    blockIndex = i;
    wrapper.classList.add("selected-block");
    const tools = element("div", undefined, "edit-tools block-tools");
    tools.setAttribute("role", "group");
    tools.setAttribute("aria-label", "段落の操作");
    const signature = isSignature(blocks[i]);
    const add = (label, disabled, action) => {
        const b = element("button", label);
        b.type = "button";
        b.disabled = disabled;
        b.onclick = action;
        tools.append(b);
    };
    add("段落を追加", false, () => {
        const id = newSheetId();
        void structure({ op: "insert_paragraph", index: i + 1, id }, () => { selectedBlock = id; blockIndex = i + 1; }).then(ok => {
            if (ok)
                byId("b-" + id)?.querySelector("textarea")?.focus();
        });
    });
    add("削除", blocks.length <= 1 || signature, () => void structure({ op: "delete_block", id: blocks[i].id }, () => {
        blockIndex = Math.max(0, i - 1);
        selectedBlock = i ? blocks[i - 1].id : blocks[1]?.id;
    }));
    for (const [label, step] of [["上へ", -1], ["下へ", 1]]) {
        const dest = i + step;
        add(label, signature || !blocks[dest] || isSignature(blocks[dest]), () => void structure({ op: "move_block", id: blocks[i].id, to: dest }));
    }
    wrapper.append(tools);
}
function renderDocumentBlocks(area, blocks) {
    const match = blocks.findIndex(b => b.id === selectedBlock);
    const index = match >= 0 ? match : Math.min(blockIndex, blocks.length - 1);
    const wrappers = blocks.map((b, i) => {
        const wrapper = element("section", undefined, "top-block");
        wrapper.tabIndex = 0;
        wrapper.dataset.blockId = b.id;
        const choose = () => { if (!wrapper.classList.contains("selected-block"))
            documentTools(blocks, wrapper, i); };
        wrapper.addEventListener("focusin", choose);
        wrapper.addEventListener("click", choose);
        wrapper.append(blockNode(b));
        return wrapper;
    });
    area.replaceChildren(...wrappers);
    if (index >= 0)
        documentTools(blocks, wrappers[index], index);
    else {
        const add = element("button", "段落を追加");
        add.type = "button";
        add.onclick = () => { const id = newSheetId(); void structure({ op: "insert_paragraph", index: 0, id }, () => { selectedBlock = id; blockIndex = 0; }); };
        area.append(add);
    }
}
async function preview(edits) {
    if (!stored)
        throw new Error("文書を開き直してください。");
    if (!edits.length)
        return { view: stored, inverse: [], unchanged: true };
    const reply = await webRequest(base + "/api/evaluate", { base_revision: stored.revision, edits });
    if ("rejected" in reply)
        throw new Error(reply.rejected);
    if ("format" in reply)
        return { view: reply, inverse: reply.inverse ?? [], unchanged: !!reply.unchanged };
    if (stored.format !== "jsheet")
        throw new Error("文書の形式が一致しません。");
    return { view: { ...stored, header: { ...stored.header, title: reply.title ?? stored.header.title }, sheets: reply.sheets, figures: reply.figures }, inverse: reply.inverse ?? [], unchanged: !!reply.unchanged };
}
function displayPreview(view) {
    model = view;
    changes.clear();
    activeField = undefined;
    render();
    panel.edited();
}
async function structure(edit, select) {
    if (!stored || navigating || busy || !finishField() || !grid.commit())
        return false;
    navigating = true;
    controls();
    try {
        if (!await grid.settle())
            return false;
        const reply = await preview([...history.pending(), edit]);
        const inverse = reply.inverse.at(-1);
        if (!inverse?.length)
            return false;
        history.record([edit], inverse);
        if (reply.unchanged)
            history.checkpoint();
        select?.();
        displayPreview(reply.view);
        errorBox.hidden = receipt.hidden = true;
        return true;
    }
    catch (e) {
        showError(e);
        return false;
    }
    finally {
        navigating = false;
        controls();
    }
}
async function travel(step) {
    if (!stored || busy || navigating || !finishField() || !grid.commit())
        return;
    navigating = true;
    controls();
    try {
        if (!await grid.settle() || !(step < 0 ? history.canUndo : history.canRedo))
            return;
        const result = await preview(history.pending(step));
        history.moved(step);
        if (result.unchanged)
            history.checkpoint();
        errorBox.hidden = receipt.hidden = true;
        displayPreview(result.view);
    }
    catch (e) {
        showError(e);
    }
    finally {
        navigating = false;
        controls();
    }
}
undoButton.onclick = () => void travel(-1);
redoButton.onclick = () => void travel(1);
let shown = "";
function render() {
    if (!model)
        return;
    const tool = toolOf(model);
    const webSlides = !desktop && model.format === "jslide";
    document.title = model.header.title + " ｜ " + (desktop ? "文書エディター" : toolNames[tool]);
    byId("filename").textContent = model.file_name;
    renderTitle();
    const description = byId("description");
    description.textContent = model.header.description ?? "";
    description.hidden = !description.textContent;
    const date = element("time", "更新 " + model.header.updated_at.slice(0, 10));
    date.dateTime = model.header.updated_at;
    byId("metadata").replaceChildren(date, ...(model.header.tags ?? []).map(t => element("span", t, "tag")));
    byId("vertical").hidden = model.format !== "jmd" || model.header.writing_mode !== "vertical";
    const outlineName = { jmd: "目次", jsheet: "シート一覧", jslide: "スライド一覧" }[model.format];
    byId("outline-name").textContent = outlineName;
    toc.setAttribute("aria-label", outlineName);
    byId("edit-hint").textContent = { jmd: "本文の入力欄を編集し、「保存」でファイルに反映します。",
        jsheet: "",
        jslide: "タイトル、本文、発表者ノートを編集し、「保存」で反映します。" }[model.format];
    byId("edit-hint").hidden = !editing || model.format === "jsheet" || webSlides;
    document.body.classList.toggle("slides-mode", webSlides);
    document.body.classList.toggle("sheet-mode", model.format === "jsheet");
    document.body.classList.toggle("sign-mode", signing);
    signButton.hidden = !!desktop || !isContract(model);
    signingBox.hidden = !signing;
    placeSigningNotice();
    document.body.dataset.tool = tool;
    if (!desktop)
        byId("tool-name").textContent = toolNames[tool];
    toc.replaceChildren();
    const blocks = byId("blocks");
    switch (model.format) {
        case "jmd":
            if (!desktop && editing)
                renderDocumentBlocks(blocks, model.blocks);
            else
                blocks.replaceChildren(...model.blocks.map(b => blockNode(b)));
            break;
        case "jsheet": {
            // Replacing the element would lose the scroll position after a save.
            const keep = blocks.firstElementChild === grid.element && shown === model.file_name + (model.selection ?? "");
            if (blocks.firstElementChild !== grid.element)
                blocks.replaceChildren(grid.element);
            grid.setEditable(editing);
            grid.load(model.sheets, model.figures, keep);
            break;
        }
        case "jslide":
            if (webSlides)
                presenter.load(model, editing);
            else
                blocks.replaceChildren(...model.slides.map((slide, i) => slideSection(slide, i)));
            break;
    }
    byId("outline").hidden = !toc.childElementCount;
    shown = model.file_name + (model.selection ?? "");
    paper.setAttribute("aria-busy", "false");
    controls();
}
function showError(e) {
    errorBox.textContent = e instanceof Error ? e.message : String(e);
    errorBox.hidden = false;
}
function webDocument(payload) {
    return webRequest(base + "/api/document", payload);
}
function mode(next, sign = false) {
    if ((next === editing && sign === signing) || !model || busy || navigating || !finishField())
        return;
    if (model.format === "jsheet") {
        if (!grid.commit())
            return;
        editing = next;
        grid.setEditable(next);
        controls();
        return;
    }
    editing = next;
    signing = sign;
    render();
    if (sign) {
        void loadSigning();
        panel.element.querySelector("h2")?.focus({ preventScroll: true });
        if (mobile.matches)
            signingBox.scrollIntoView();
    }
}
/** Refresh signature records independently of the body the reader has open. */
async function loadSigning() {
    if (!model || desktop || !isContract(model)) {
        panel.clear();
        return false;
    }
    try {
        await panel.load();
        return true;
    }
    catch (e) {
        showError("署名状態を読み込めませんでした。" + (e instanceof Error ? e.message : String(e)));
        return false;
    }
}
/** A sheet starts ready for input; the other formats start in the reading view. */
function show(view, continueSigning = false) {
    activeField = undefined;
    history.clear();
    selectedBlock = undefined;
    blockIndex = 0;
    stored = model = view;
    presenter.first();
    editing = view.format === "jsheet";
    signing = continueSigning && isContract(view);
    changes.clear();
    panel.clear();
    render();
    void loadSigning();
    if (view.format === "jsheet")
        grid.focus();
}
async function openFile(command) {
    if (!desktop || busy)
        return;
    busy = "open";
    paper.inert = true;
    controls();
    try {
        await readyBody();
        const view = await desktop.invoke(command, { hasChanges: hasChanges() });
        if (!view)
            return;
        errorBox.hidden = receipt.hidden = true;
        paper.inert = false;
        show(view);
    }
    catch (e) {
        showError(e);
    }
    finally {
        busy = undefined;
        paper.inert = false;
        controls();
    }
}
async function save() {
    if (!model || busy || navigating || !finishField() || !grid.commit())
        return false;
    const active = document.activeElement;
    const cursor = active instanceof HTMLTextAreaElement || active instanceof HTMLInputElement ?
        [active.selectionStart, active.selectionEnd] : null;
    busy = "save";
    paper.inert = true;
    errorBox.hidden = receipt.hidden = true;
    controls();
    try {
        if (!await grid.settle())
            return false;
        const confirmation = !desktop && isContract(model) && hasChanges() ? await panel.confirmSave() : undefined;
        if (confirmation === null)
            return false;
        const request = { base_revision: model.revision, edits: pendingEdits() };
        const previousHash = stored?.content_hash ?? model.content_hash;
        model = desktop ? await desktop.invoke("save_document", { selection: model.selection, request })
            : await webDocument(request);
        if (!desktop)
            history.checkpoint(model.inverse);
        stored = model;
        changes.clear();
        if (previousHash !== model.content_hash || panel.needsReload)
            panel.clear();
        else
            panel.edited();
        render();
        byId("hash").textContent = model.content_hash;
        const signingNotice = byId("signing-save-notice");
        signingNotice.hidden = true;
        receipt.hidden = false;
        if (await loadSigning() && confirmation && model.content_hash !== previousHash) {
            const message = panel.saveNotice(confirmation);
            signingNotice.textContent = message;
            signingNotice.hidden = !message;
        }
        return true;
    }
    catch (e) {
        if (e instanceof HttpError && e.status === 409 && isContract(model))
            panel.requireReload();
        showError(e);
        return false;
    }
    finally {
        busy = undefined;
        paper.inert = false;
        controls();
        if (active instanceof HTMLElement && active.id) {
            const next = document.getElementById(active.id);
            next?.focus({ preventScroll: true });
            if (cursor && (next instanceof HTMLTextAreaElement || next instanceof HTMLInputElement))
                next.setSelectionRange(cursor[0], cursor[1]);
        }
    }
}
readButton.addEventListener("click", () => mode(false));
editButton.addEventListener("click", () => mode(true));
signButton.addEventListener("click", () => mode(false, true));
saveButton.addEventListener("click", save);
const fileMenu = byId("file-menu");
const homeLink = byId("home");
fileMenu.hidden = !!desktop;
homeLink.hidden = byId("save-as").hidden = !base;
homeLink.addEventListener("click", e => {
    // Safari on iOS does not ask before leaving, so ask here in every browser.
    if (hasChanges() && !confirm("保存していない変更があります。破棄して一覧へ戻りますか？")) {
        e.preventDefault();
        return;
    }
    leaving = true;
});
document.addEventListener("click", e => { if (!fileMenu.contains(e.target))
    fileMenu.open = false; });
fileMenu.addEventListener("keydown", e => {
    if (e.key === "Escape") {
        fileMenu.open = false;
        fileMenu.querySelector("summary").focus();
    }
});
const askCopyName = nameDialog(byId("copy"), async (name) => {
    if (!model)
        return;
    const copy = await webRequest(base + "/api/copy", { name, base_revision: model.revision, edits: pendingEdits() });
    leaving = true;
    location.href = "/files/" + encodeURIComponent(copy.name) + "/";
});
byId("save-as").addEventListener("click", async () => {
    fileMenu.open = false;
    if (!model || busy || navigating || !finishField() || !grid.commit() || !await grid.settle())
        return;
    if (hasChanges()) {
        const dialog = byId("copy-confirm");
        if (dialog.open)
            return;
        const decision = new Promise(resolve => dialog.addEventListener("close", () => resolve(dialog.returnValue === "continue"), { once: true }));
        dialog.returnValue = "cancel";
        dialog.showModal();
        if (!await decision)
            return;
    }
    askCopyName(model.file_name.replace(/\.[^.]+$/, "") + " のコピー");
});
function slideNumbers(numbers) {
    const labels = numbers.slice(0, 5).map(n => n + "枚目");
    if (numbers.length > 5)
        labels.push("ほか" + (numbers.length - 5) + "枚");
    return labels.join("、");
}
async function confirmPdf(view) {
    if (isContract(view)) {
        const state = await webRequest(base + "/api/signing");
        return state.stale || !state.signers.some(s => s.signed_at != null) ||
            confirm("書き出す PDF には、この画面の記名押印（模擬）は入りません。記名押印欄は、印の場所を示した空欄で出力されます。書き出しますか？");
    }
    if (view.format !== "jslide")
        return true;
    const check = await webRequest(base + "/api/pdf/check");
    const lines = [];
    if (check.overflow_slides.length)
        lines.push(slideNumbers(check.overflow_slides) +
            "のスライドは、文字が枠に収まっていません。PDF には枠に収まる行までを出力し、残りの行は出力しません。");
    if (check.unplaced_content_slides.length)
        lines.push(slideNumbers(check.unplaced_content_slides) +
            "のスライドには、配置に欄の無い内容があり、PDF に出力しません。");
    return !lines.length || confirm(lines.join("\n") + "書き出しますか？");
}
byId("export-pdf").addEventListener("click", async () => {
    fileMenu.open = false;
    if (!model || busy || navigating || !finishField() || !grid.commit() || !await grid.settle())
        return;
    if (hasChanges() && !(confirm("未保存の変更を保存してから PDF を書き出しますか？") && await save()))
        return;
    errorBox.hidden = true;
    status.textContent = "PDF を作成中…";
    try {
        if (!await confirmPdf(model))
            return;
        const res = await fetch(base + "/api/pdf");
        if (!res.ok)
            throw new Error((await res.json()).error);
        const link = element("a");
        link.href = URL.createObjectURL(await res.blob());
        link.download = model.file_name.replace(/\.[^.]+$/, "") + ".pdf";
        link.click();
        setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
    }
    catch (e) {
        showError(e);
    }
    finally {
        controls();
    }
});
openButton.hidden = sampleButton.hidden = !desktop;
openButton.addEventListener("click", () => openFile("open_document"));
sampleButton.addEventListener("click", () => openFile("open_sample"));
document.addEventListener("keydown", e => {
    const key = e.key.toLowerCase();
    if (!desktop && !e.isComposing && (e.ctrlKey || e.metaKey) && !e.altKey &&
        (key === "z" || (key === "y" && e.ctrlKey && !e.metaKey && !e.shiftKey))) {
        const target = e.target;
        if (target instanceof HTMLElement && target.closest("input,textarea,[contenteditable=true]") && !grid.selecting(target))
            return;
        e.preventDefault();
        void travel(key === "z" && !e.shiftKey ? -1 : 1);
        return;
    }
    if (!e.isComposing && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void save();
    }
    else if (!desktop && model?.format === "jslide" && !busy && !e.isComposing && !e.defaultPrevented
        && !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && (e.key === "PageDown" || e.key === "PageUp")
        && e.target instanceof HTMLElement && !e.target.isContentEditable
        && !e.target.closest("input, textarea, select, dialog, .menu[open]")) {
        e.preventDefault();
        presenter.move(e.key === "PageDown" ? 1 : -1);
    }
});
window.addEventListener("beforeunload", e => {
    if (hasChanges() && !leaving) {
        e.preventDefault();
        e.returnValue = "";
    }
});
let bodyFonts;
function readyBody() {
    bodyFonts ??= loadBodyFonts(desktop ? name => desktop.invoke("body_font", { name }) : undefined)
        .catch(() => {
        bodyFonts = undefined;
        throw new Error("同梱の本文フォントを読み込めません。文書を開き直してください。");
    });
    return bodyFonts;
}
async function loadDocument(continueSigning = false) {
    busy = "open";
    paper.inert = true;
    controls();
    try {
        const [view] = await Promise.all([desktop ? desktop.invoke("current_document") : webDocument(), readyBody()]);
        busy = undefined;
        if (view) {
            paper.inert = false;
            errorBox.hidden = receipt.hidden = true;
            show(view, continueSigning);
        }
        else
            controls();
    }
    catch (e) {
        busy = undefined;
        controls();
        status.textContent = "読込エラー";
        showError(e);
    }
    finally {
        paper.inert = false;
        paper.setAttribute("aria-busy", "false");
    }
}
void loadDocument();
function refreshContract() {
    if (!document.hidden && !busy && !desktop && model && isContract(model))
        void loadSigning();
}
window.addEventListener("focus", refreshContract);
document.addEventListener("visibilitychange", refreshContract);
if (!desktop)
    window.setInterval(refreshContract, 5000);
if (!desktop)
    setupTemplates(base);
