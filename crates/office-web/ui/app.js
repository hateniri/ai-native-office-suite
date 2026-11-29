function element(tag, text, cls) {
    const el = document.createElement(tag);
    if (text !== undefined)
        el.textContent = text;
    if (cls)
        el.className = cls;
    return el;
}
function byId(id) {
    return document.getElementById(id);
}
let model;
let editing = false;
let busy = false;
const changes = new Map();
const readButton = byId("read");
const editButton = byId("edit");
const saveButton = byId("save");
const status = byId("status");
const paper = byId("document");
const toc = byId("contents");
const receipt = byId("receipt");
const errorBox = byId("error");
const mobile = matchMedia("(max-width: 760px)");
byId("outline").open = !mobile.matches;
function key(id, path, part) {
    return [id, ...path, part].join("-");
}
function current(id, path, part, original = "") {
    return changes.get(key(id, path, part))?.text ?? original;
}
function controls() {
    readButton.disabled = editButton.disabled = saveButton.disabled = busy || !model;
    readButton.setAttribute("aria-pressed", String(!editing));
    editButton.setAttribute("aria-pressed", String(editing));
    status.textContent = busy ? "保存中…" : changes.size ? "未保存の変更あり" : "保存済み";
}
function input(id, path, part, original, label) {
    const fragment = document.createDocumentFragment();
    const field = element("textarea");
    const address = key(id, path, part);
    field.id = "edit-" + address;
    field.value = current(id, path, part, original);
    field.rows = Math.min(7, Math.max(1, field.value.split("\n").length, Math.ceil(field.value.length / 32)));
    field.toggleAttribute("data-changed", changes.has(address));
    const caption = element("label", label);
    caption.htmlFor = field.id;
    field.addEventListener("input", () => {
        if (field.value === original)
            changes.delete(address);
        else
            changes.set(address, { block_id: id, inline_path: path, part, text: field.value });
        field.toggleAttribute("data-changed", changes.has(address));
        receipt.hidden = true;
        controls();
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
function blockNode(b, inItem = false) {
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
            if (editing) {
                root = element("div", undefined, "edit-block");
                const label = heading ? "見出し " + level : inItem ? "箇条書きの本文" : "段落の本文";
                root.append(inlineNodes(runs, b.id, label));
            }
            else {
                root = heading ? document.createElement("h" + Math.min(6, level + 1)) : element("p");
                if (heading) {
                    root.className = "body-heading";
                    if (level === 6)
                        root.setAttribute("aria-level", "7");
                }
                root.append(inlineNodes(runs, b.id));
            }
            if (heading) {
                const entry = element("a", textOf(runs, b.id) || "見出し", level > 1 ? "subheading" : "");
                entry.href = "#b-" + b.id;
                entry.addEventListener("click", () => {
                    toc.querySelector("[aria-current]")?.removeAttribute("aria-current");
                    entry.setAttribute("aria-current", "location");
                });
                toc.append(entry);
            }
            break;
        }
        case "list": {
            const list = a.ordered === true ? element("ol") : element("ul");
            if (list instanceof HTMLOListElement && typeof a.start === "number")
                list.start = a.start;
            list.append(...children.map(c => blockNode(c)));
            root = list;
            break;
        }
        case "list_item":
            root = element("li");
            if (children.length)
                root.append(...children.map(c => blockNode(c, true)));
            else
                root.append(inlineNodes([{ t: "text", text: "" }], b.id, editing ? "箇条書きの本文" : undefined));
            break;
        case "table": {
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
                    td.append(inlineNodes(cell.content ?? [], cell.id));
                    tr.append(td);
                });
            }
            root.append(table);
            break;
        }
        case "quote":
            root = element("blockquote");
            root.append(...children.map(c => blockNode(c)));
            break;
        case "callout":
            root = element("aside", undefined, "callout");
            root.append(caption(a.kind === "decision" ? "決定事項" : a.kind === "warning" ? "注意" : "補足"), ...children.map(c => blockNode(c)));
            break;
        case "columns":
            root = element("div");
            root.append(...children.map(c => blockNode(c)));
            break;
        case "code":
            root = element("pre");
            root.append(element("code", textOf(contents, b.id)));
            break;
        case "divider":
            root = element("hr");
            break;
        case "embed":
        case "image":
            root = element("div", undefined, "protected");
            root.append(caption(b.type === "embed" ? "埋め込み" : "画像"), String(a.caption ?? a.alt ?? a.view ?? a.source ?? ""));
            break;
        case "footnote": {
            root = element("aside", undefined, "footnote");
            const name = String(a.name ?? "");
            const note = caption("注 " + name);
            note.id = "note-" + name;
            root.append(note, ...children.map(c => blockNode(c)));
            break;
        }
        default:
            root = element("details", undefined, "protected");
            root.append(element("summary", "原文を保持 · " + b.type), element("pre", b.markdown ?? b.type));
    }
    root.id = "b-" + b.id;
    return root;
}
function render() {
    if (!model)
        return;
    document.title = model.header.title + " ｜ 文書エディター";
    byId("filename").textContent = model.file_name;
    byId("title").textContent = model.header.title;
    const description = byId("description");
    description.textContent = model.header.description ?? "";
    description.hidden = !description.textContent;
    const date = element("time", "更新 " + model.header.updated_at.slice(0, 10));
    date.dateTime = model.header.updated_at;
    byId("metadata").replaceChildren(date, ...(model.header.tags ?? []).map(t => element("span", t, "tag")));
    byId("vertical").hidden = model.header.writing_mode !== "vertical";
    byId("edit-hint").hidden = !editing;
    toc.replaceChildren();
    byId("blocks").replaceChildren(...model.blocks.map(b => blockNode(b)));
    byId("outline").hidden = !toc.childElementCount;
    paper.setAttribute("aria-busy", "false");
    controls();
}
function showError(e) {
    errorBox.textContent = e instanceof Error ? e.message : String(e);
    errorBox.hidden = false;
}
async function request(init) {
    const res = await fetch("/api/document", init);
    const data = await res.json();
    if (!res.ok)
        throw new Error(data.error ?? "文書を読み書きできませんでした。");
    return data;
}
function mode(next) {
    if (next === editing || !model || busy)
        return;
    editing = next;
    render();
}
async function save() {
    if (!model || busy)
        return;
    const active = document.activeElement;
    const cursor = active instanceof HTMLTextAreaElement ? [active.selectionStart, active.selectionEnd] : null;
    busy = true;
    paper.inert = true;
    errorBox.hidden = receipt.hidden = true;
    controls();
    try {
        model = await request({ method: "POST", headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ base_revision: model.revision, edits: [...changes.values()] }) });
        changes.clear();
        render();
        byId("hash").textContent = model.content_hash;
        receipt.hidden = false;
    }
    catch (e) {
        showError(e);
    }
    finally {
        busy = false;
        paper.inert = false;
        controls();
        if (active instanceof HTMLElement && active.id) {
            const next = document.getElementById(active.id);
            next?.focus({ preventScroll: true });
            if (cursor && next instanceof HTMLTextAreaElement)
                next.setSelectionRange(cursor[0], cursor[1]);
        }
    }
}
readButton.addEventListener("click", () => mode(false));
editButton.addEventListener("click", () => mode(true));
saveButton.addEventListener("click", save);
document.addEventListener("keydown", e => {
    if (!e.isComposing && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void save();
    }
});
window.addEventListener("beforeunload", e => {
    if (changes.size) {
        e.preventDefault();
        e.returnValue = "";
    }
});
request().then(view => { model = view; render(); }).catch(e => {
    status.textContent = "読込エラー";
    paper.setAttribute("aria-busy", "false");
    showError(e);
});
export {};
