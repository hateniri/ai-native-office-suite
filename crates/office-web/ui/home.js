import { desktop, nativeShell, element, nameDialog, request, toolNames } from "./dom.js";
const tools = [
    { tool: "document", purpose: "報告書や議事録など、文章の書類", create: "新しい文章を作る", file: "週次報告",
        icon: "M6 3h9l4 4v14H6zM9 10h7M9 13.5h7M9 17h5" },
    { tool: "sheet", purpose: "見積書や請求書など、計算する表", create: "新しい表を作る", file: "見積書",
        icon: "M4 5h16v14H4zM4 10h16M4 14.5h16M10 5v14" },
    { tool: "slides", purpose: "提案や説明に使うスライド", create: "新しいスライドを作る", file: "提案",
        icon: "M3 5h18v11H3zM12 16v4M8 20h8M7 9h6M7 12h9" },
    { tool: "contract", purpose: "記名押印欄と署名の順番がある契約書", create: "新しい契約書を作る", file: "業務委託契約書",
        icon: "M6 3h9l4 4v7M6 3v18h6M9 9h7M9 12.5h4M17 21a3.5 3.5 0 1 0 0-7a3.5 3.5 0 0 0 0 7z" },
];
const list = document.querySelector("#tools");
const errorBox = document.querySelector("#error");
const address = (name) => "/files/" + encodeURIComponent(name) + "/";
const day = new Intl.DateTimeFormat("ja-JP", { month: "long", day: "numeric", hour: "2-digit", minute: "2-digit" });
let renaming = "";
const askRename = nameDialog(document.querySelector("#rename"), async (new_name) => {
    await request("/api/library", { name: renaming, new_name }, "PATCH");
    document.querySelector("#rename").close();
    await refresh();
});
function action(label, run) {
    const button = element("button", label);
    button.type = "button";
    button.onclick = async () => {
        button.disabled = true;
        try {
            await run();
        }
        catch (e) {
            errorBox.textContent = e instanceof Error ? e.message : String(e);
            errorBox.hidden = false;
        }
        finally {
            button.disabled = false;
        }
    };
    return button;
}
const dialog = document.querySelector("#create");
let creating = "document";
const askName = nameDialog(dialog, async (title) => {
    const { name } = await request("/api/library", { tool: creating, title });
    location.href = address(name);
});
function icon(path) {
    const namespace = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(namespace, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    const shape = document.createElementNS(namespace, "path");
    shape.setAttribute("d", path);
    svg.append(shape);
    return svg;
}
function fileRow(entry) {
    const row = element("li");
    const link = element("a");
    link.href = address(entry.name);
    const time = element("time", day.format(entry.modified) + " 更新");
    time.dateTime = new Date(entry.modified).toISOString();
    const detail = element("span", undefined, "file-detail");
    detail.append(element("span", entry.name), time);
    link.append(element("span", entry.title, "file-title"), detail);
    const actions = element("div", undefined, "file-actions");
    actions.append(action("名前の変更", () => { renaming = entry.name; askRename(entry.name.replace(/\.[^.]+$/, "")); }), action("削除", async () => {
        if (!confirm("「" + entry.name + "」を削除した文書へ移しますか？"))
            return;
        await request("/api/library", { name: entry.name }, "DELETE");
        await refresh();
    }));
    row.append(link, actions);
    return row;
}
async function refresh() {
    try {
        const { files, trash = [] } = await request("/api/library");
        errorBox.hidden = true;
        const removed = document.querySelector("#trash-files");
        removed.replaceChildren(...trash.map(item => {
            const row = element("li");
            row.append(element("span", item.original), action("元に戻す", async () => {
                await request("/api/library/trash/" + encodeURIComponent(item.name), {});
                await refresh();
            }));
            return row;
        }));
        if (!trash.length)
            removed.append(element("li", "削除した文書はありません。"));
        const sections = tools.map(({ tool, purpose, create, file, icon: path }) => {
            const section = element("section", undefined, "tool");
            section.dataset.tool = tool;
            const heading = element("h2", toolNames[tool]);
            heading.id = "tool-" + tool;
            section.setAttribute("aria-labelledby", heading.id);
            const head = element("div", undefined, "tool-head");
            const title = element("div");
            title.append(heading, element("p", purpose));
            head.append(icon(path), title);
            const own = files.filter(f => f.tool === tool).sort((a, b) => b.modified - a.modified);
            const rows = element("ul", undefined, "files");
            rows.append(...own.map(fileRow));
            const add = element("button", create, "create");
            add.type = "button";
            add.onclick = () => {
                creating = tool;
                dialog.querySelector("h2").textContent = create;
                askName(file);
            };
            section.append(head, own.length ? rows : element("p", "まだ文書がありません。", "empty"), add);
            return section;
        });
        const damaged = files.filter(f => f.error);
        if (damaged.length) {
            const section = element("section", undefined, "damaged");
            section.append(element("h2", "開けないファイル"));
            for (const f of damaged)
                section.append(element("p", f.name + " — " + f.error));
            sections.push(section);
        }
        list.replaceChildren(...sections);
    }
    catch (e) {
        errorBox.textContent = "一覧を読み込めませんでした。" + (e instanceof Error ? e.message : String(e));
        errorBox.hidden = false;
    }
    finally {
        list.setAttribute("aria-busy", "false");
    }
}
// Returning with the back button must show the latest names and times.
window.addEventListener("pageshow", () => void refresh());
if (desktop) {
    document.title = "JKオフィス";
    const chooseTool = () => document.querySelector(".tool .create")?.focus();
    const shell = nativeShell({
        dirty: () => false, save: async () => true, action: command => { if (command === "new")
            chooseTool(); },
        error: e => { errorBox.textContent = String(e); errorBox.hidden = false; }
    });
    const choose = document.querySelector("#choose-folder");
    choose.hidden = false;
    choose.onclick = () => { void shell?.open("folder"); };
    if (location.hash === "#new") {
        history.replaceState(null, "", "/");
        void refresh().then(chooseTool);
    }
}
