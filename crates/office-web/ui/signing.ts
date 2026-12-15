import {element} from "./dom.js";

export interface SigningState {
  parties: {label: string; name: string}[];
  content_hash: string;
  signers: {party: number; name: string; signed_at: string | null}[];
  started: boolean;
  stale: boolean;
}
interface Host {
  request(payload?: unknown): Promise<SigningState>;
  /** Resolves to false when the contract still has unsaved input. */
  ready(): Promise<boolean>;
  /** The marks in the document changed. */
  changed(): void;
  failed(error: unknown): void;
}

const when = new Intl.DateTimeFormat("ja-JP", {month:"long", day:"numeric", hour:"2-digit", minute:"2-digit"});
const signed = (time: string) => when.format(new Date(time)) + " 記名押印";

/** The family name in a red ring, drawn only for a recorded signing. */
function seal(name: string): HTMLElement {
  const mark = element("span", [...name.split(/\s/)[0]!].slice(0,4).join(""), "seal");
  mark.setAttribute("role", "img");
  mark.setAttribute("aria-label", name + " の印");
  return mark;
}

/** The signature table as one box per party. `rows` excludes the header row. */
export function signatureField(labels: string[], rows: string[][], state?: SigningState): HTMLElement {
  const root = element("div", undefined, "signature-field");
  const valid = state?.started && !state.stale ? state : undefined;
  const next = valid?.signers.find(s => !s.signed_at);
  labels.forEach((label, n) => {
    const box = element("section", undefined, "party");
    box.id = "party-" + n;
    box.append(element("h3", label));
    const lines = rows.map(row => row[n] ?? "");
    const name = (lines.pop() ?? "").replace(/[\s　]*[㊞印]\s*$/, "");
    box.append(...lines.map(line => element("p", line)));
    const own = valid?.signers.find(s => s.party === n);
    const last = element("p", undefined, "signer");
    last.append(element("span", name), own?.signed_at ? seal(own.name) : element("span", "印", "seal-place"));
    box.append(last);
    if (own?.signed_at) box.append(element("p", signed(own.signed_at), "signed-at"));
    else if (own && own === next) {
      box.dataset.next = "";
      box.append(element("p", "次はここに記名押印します", "signed-at"));
    }
    root.append(box);
  });
  return root;
}

/** Who signs, where and in which order, followed by each signer's own step. */
export class SigningPanel {
  readonly element = element("div", undefined, "signing-panel");
  state: SigningState | undefined;
  private order: {party: number; name: string}[] = [];
  private busy = false;

  constructor(private readonly host: Host) {}

  clear(): void { this.state = undefined; this.order = []; this.element.replaceChildren(); }

  async load(): Promise<void> {
    this.accept(await this.host.request());
  }
  private accept(state: SigningState): void {
    const known = this.state?.parties;
    if (!known || JSON.stringify(known) !== JSON.stringify(state.parties)) {
      this.order = state.parties.map(({name}, party) => ({party, name}));
    }
    this.state = state;
    this.render();
    this.host.changed();
  }
  private async act(payload: (state: SigningState) => unknown): Promise<void> {
    if (this.busy || !this.state) return;
    this.busy = true;
    this.element.inert = true;
    try {
      // Saving first reloads the state, so the payload is built afterwards.
      if (await this.host.ready()) this.accept(await this.host.request(payload(this.state)));
    } catch (e) { this.host.failed(e); }
    finally {
      this.busy = false;
      this.element.inert = false;
      this.element.querySelector<HTMLElement>("h2")?.focus({preventScroll:true});
    }
  }
  private show(party: number): void {
    document.getElementById("party-" + party)?.scrollIntoView({block:"center", behavior:"smooth"});
  }
  private place(party: number): HTMLElement {
    const link = element("button", (this.state?.parties[party]?.label ?? "") + "の欄", "place");
    link.type = "button";
    link.onclick = () => this.show(party);
    return link;
  }

  private render(): void {
    const state = this.state!;
    const next = state.signers.findIndex(s => !s.signed_at);
    const title = element("h2", state.stale ? "契約書が変わりました" : !state.started ? "署名の順番を決める"
      : next < 0 ? "全員の記名押印がそろいました" : (next + 1) + "番目の署名");
    title.tabIndex = -1;
    const steps = element("ol", undefined, "steps");
    this.element.replaceChildren(title, steps);
    if (!state.started) this.renderOrder(steps);
    else {
      steps.append(...state.signers.map((s, n) => {
        const item = element("li");
        const current = !state.stale && n === next;
        if (current) item.setAttribute("aria-current", "step");
        if (!state.stale && s.signed_at) item.dataset.state = "done";
        item.append(element("strong", s.name), this.place(s.party),
          element("span", state.stale ? "無効" : s.signed_at ? signed(s.signed_at) : current ? "この人の番です" : "順番待ち", "step-state"));
        return item;
      }));
      if (state.stale) {
        title.after(element("p", "署名を始めた後に内容が変わったため、これまでの記録は使えません。最初からやり直してください。"));
      } else if (next >= 0) this.renderSign(next);
      const reset = element("button", "最初からやり直す", "secondary");
      reset.type = "button";
      reset.onclick = () => {
        if (confirm("これまでの記名押印の記録を消して、順番を決めるところからやり直しますか？")) void this.act(() => ({action:"reset"}));
      };
      this.element.append(reset);
    }
    this.element.append(element("p", "流れを確かめるための画面です。本人確認、相手への送付、法的な電子署名は行いません。記録は契約書と同じフォルダーに残り、PDF には入りません。", "limits"));
  }
  private renderOrder(steps: HTMLElement): void {
    this.order.forEach((signer, n) => {
      const item = element("li");
      const label = this.state!.parties[signer.party]!.label;
      const name = element("input");
      name.value = signer.name;
      name.maxLength = 40;
      name.setAttribute("aria-label", label + " の署名者の氏名");
      name.oninput = () => { signer.name = name.value; };
      item.append(name, this.place(signer.party));
      if (n > 0) {
        const up = element("button", "先にする", "secondary");
        up.type = "button";
        up.setAttribute("aria-label", label + " を先にする");
        up.onclick = () => {
          this.order.splice(n - 1, 0, ...this.order.splice(n, 1));
          this.render();
          steps.ownerDocument.querySelector<HTMLElement>(".signing-panel h2")?.focus({preventScroll:true});
        };
        item.append(up);
      }
      steps.append(item);
    });
    const start = element("button", "この順番で署名を始める", "primary");
    start.type = "button";
    start.onclick = () => this.act(state => ({action:"start", content_hash:state.content_hash, signers:this.order}));
    this.element.append(start);
  }
  private renderSign(position: number): void {
    const {name, party} = this.state!.signers[position]!;
    const form = element("form", undefined, "sign-form");
    const agree = element("input");
    agree.type = "checkbox";
    agree.required = true;
    const label = element("label");
    label.append(agree, "契約書の内容を確認し、合意します");
    const button = element("button", name + " として記名押印する", "primary");
    button.type = "submit";
    form.append(label, button);
    form.onsubmit = async e => {
      e.preventDefault();
      await this.act(state => ({action:"sign", content_hash:state.content_hash, position}));
      this.show(party);
    };
    this.element.append(form);
  }
}
