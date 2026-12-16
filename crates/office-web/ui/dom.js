export function element(name, text, className) {
    const result = document.createElement(name);
    if (text !== undefined)
        result.textContent = text;
    if (className)
        result.className = className;
    return result;
}
export class HttpError extends Error {
    status;
    constructor(status, message) {
        super(message);
        this.status = status;
    }
}
export async function request(url, payload, method = "POST") {
    const res = await workspaceFetch(url, payload === undefined ? undefined : {
        method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(payload)
    });
    const data = await res.json();
    if (!res.ok)
        throw new HttpError(res.status, data.error ?? "文書を読み書きできませんでした。");
    return data;
}
/** A dialog asking for one name. It stays open with the reason until `submit` succeeds. */
export function nameDialog(dialog, submit) {
    const field = dialog.querySelector("input");
    const problem = dialog.querySelector(".dialog-error");
    const buttons = dialog.querySelectorAll("button");
    let busy = false;
    const wait = (next) => { busy = next; buttons.forEach(b => { b.disabled = next; }); };
    dialog.querySelector("[data-cancel]").onclick = () => dialog.close();
    dialog.oncancel = e => { if (busy)
        e.preventDefault(); };
    dialog.querySelector("form").onsubmit = async (e) => {
        e.preventDefault();
        if (busy)
            return;
        problem.hidden = true;
        wait(true);
        try {
            await submit(field.value);
        }
        catch (error) {
            problem.textContent = error instanceof Error ? error.message : String(error);
            problem.hidden = false;
        }
        finally {
            wait(false);
        }
        if (!problem.hidden)
            field.focus();
    };
    return name => {
        problem.hidden = true;
        field.value = name;
        dialog.showModal();
        field.select();
    };
}
/** The tools as they are named on the entrance page and in the title bar. */
export const toolNames = { document: "JK文章", sheet: "JK表計算", slides: "JKプレゼン", contract: "JK契約書" };
export const generation = Number(document.querySelector('meta[name="jk-workspace"]')?.content);
export const desktop = generation ? window.__TAURI__?.core : undefined;
export async function workspaceFetch(url, options) {
    if (!desktop || !options || (options.method ?? "GET") === "GET")
        return fetch(url, options);
    const headers = new Headers(options.headers);
    headers.set("X-JK-Workspace", String(generation));
    // A WebKitGTK custom scheme can read a byte body, but cannot stream a File.
    let body = options.body;
    if (body instanceof Blob) {
        if (body.type && !headers.has("Content-Type"))
            headers.set("Content-Type", body.type);
        body = await body.arrayBuffer();
    }
    return fetch(url, { ...options, headers, body });
}
export function nativeShell(client) {
    const os = desktop;
    if (!os)
        return;
    document.documentElement.classList.add("native");
    let transitioning = false;
    let externalPending = false;
    async function leave(close) {
        if (!client.dirty())
            return true;
        const choice = await os.invoke("confirm_leave", { close });
        return choice === "discard" || (choice === "save" && await client.save());
    }
    async function transition(run) {
        if (transitioning)
            return;
        transitioning = true;
        try {
            await run();
        }
        catch (e) {
            client.error(e);
        }
        finally {
            transitioning = false;
            if (externalPending) {
                externalPending = false;
                action("external");
            }
        }
    }
    const home = () => transition(async () => { if (await leave(false))
        location.assign("/"); });
    const open = (kind) => transition(async () => {
        const token = await os.invoke("pick_location", { kind });
        if (token === null)
            return;
        const approved = await leave(false);
        const path = await os.invoke("finish_open", { token, approved, generation });
        if (path)
            location.assign(path);
    });
    function action(command) {
        if (command === "external" && transitioning)
            externalPending = true;
        else if (command === "external" || command === "open" || command === "folder")
            void open(command);
        else if (command === "close")
            void transition(async () => { if (await leave(true))
                await os.invoke("close_window"); });
        else if (command === "new") {
            if (location.pathname === "/")
                client.action("new");
            else
                void transition(async () => { if (await leave(false))
                    location.assign("/#new"); });
        }
        else
            client.action(command);
    }
    window.addEventListener("jk-menu", e => action(e.detail));
    window.addEventListener("contextmenu", e => {
        e.preventDefault();
        if (e.target instanceof HTMLElement && e.target.closest("input:not([readonly]):not([disabled]),textarea:not([readonly]):not([disabled]),[contenteditable=true]")) {
            e.target.focus();
            void os.invoke("edit_context").catch(client.error);
        }
    });
    window.addEventListener("wheel", e => { if (e.ctrlKey)
        e.preventDefault(); }, { passive: false });
    window.addEventListener("gesturestart", e => e.preventDefault(), { passive: false });
    window.addEventListener("touchmove", e => { if (e.touches.length > 1)
        e.preventDefault(); }, { passive: false });
    // Pick up an association delivered before the WebView installed its listeners.
    void os.invoke("shell_ready").then(pending => { if (pending)
        action("external"); }).catch(client.error);
    return { home, open };
}
