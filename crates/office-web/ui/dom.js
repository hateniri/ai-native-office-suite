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
    const res = await fetch(url, payload === undefined ? undefined : {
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
