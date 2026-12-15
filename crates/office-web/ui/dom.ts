export function element<K extends keyof HTMLElementTagNameMap>(name: K, text?: string, className?: string): HTMLElementTagNameMap[K] {
  const result = document.createElement(name);
  if (text !== undefined) result.textContent = text;
  if (className) result.className = className;
  return result;
}

export class HttpError extends Error {
  constructor(readonly status: number, message: string) { super(message); }
}

export async function request<T>(url: string, payload?: unknown, method = "POST"): Promise<T> {
  const res = await fetch(url, payload === undefined ? undefined : {
    method, headers:{"Content-Type":"application/json"}, body:JSON.stringify(payload)
  });
  const data = await res.json();
  if (!res.ok) throw new HttpError(res.status, data.error ?? "文書を読み書きできませんでした。");
  return data as T;
}

/** A dialog asking for one name. It stays open with the reason until `submit` succeeds. */
export function nameDialog(dialog: HTMLDialogElement, submit: (name: string) => Promise<void>): (name: string) => void {
  const field = dialog.querySelector("input")!;
  const problem = dialog.querySelector<HTMLElement>(".dialog-error")!;
  const buttons = dialog.querySelectorAll("button");
  let busy = false;
  const wait = (next: boolean) => { busy = next; buttons.forEach(b => { b.disabled = next; }); };
  dialog.querySelector<HTMLElement>("[data-cancel]")!.onclick = () => dialog.close();
  dialog.oncancel = e => { if (busy) e.preventDefault(); };
  dialog.querySelector("form")!.onsubmit = async e => {
    e.preventDefault();
    if (busy) return;
    problem.hidden = true;
    wait(true);
    try { await submit(field.value); }
    catch (error) {
      problem.textContent = error instanceof Error ? error.message : String(error);
      problem.hidden = false;
    } finally { wait(false); }
    if (!problem.hidden) field.focus();
  };
  return name => {
    problem.hidden = true;
    field.value = name;
    dialog.showModal();
    field.select();
  };
}

/** The tools as they are named on the entrance page and in the title bar. */
export const toolNames = {document:"JK文章", sheet:"JK表計算", slides:"JKプレゼン", contract:"JK契約書"} as const;
export type Tool = keyof typeof toolNames;
