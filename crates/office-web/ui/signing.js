import { element, HttpError } from "./dom.js";
const when = new Intl.DateTimeFormat("ja-JP", { month: "long", day: "numeric", hour: "2-digit", minute: "2-digit" });
const signed = (time) => when.format(new Date(time)) + " 記名押印";
/** The family name in a red ring, drawn only for a recorded signing. */
function seal(name) {
    const mark = element("span", [...name.split(/\s/)[0]].slice(0, 4).join(""), "seal");
    mark.setAttribute("role", "img");
    mark.setAttribute("aria-label", name + " の印");
    return mark;
}
/** The signature table as one box per party. `rows` excludes the header row. */
export function signatureField(labels, rows, state, dirty = false) {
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
        last.append(element("span", name), own?.signed_at && !dirty ? seal(own.name) : element("span", "印", "seal-place"));
        box.append(last);
        if (own?.signed_at)
            box.append(element("p", dirty ? "本文を変更中のため、印を表示していません" : signed(own.signed_at), "signed-at"));
        else if (!dirty && own && own === next) {
            box.dataset.next = "";
            box.append(element("p", "次はここに記名押印します", "signed-at"));
        }
        root.append(box);
    });
    return root;
}
/** Who signs, where and in which order, followed by each signer's own step. */
export class SigningPanel {
    host;
    element = element("div", undefined, "signing-panel");
    notice = element("div", undefined, "signing-notice");
    message = element("span");
    reload = element("button", "読み直す", "primary");
    state;
    order = [];
    busy = false;
    conflict = false;
    choosingOrder = false;
    generation = 0;
    wasDirty = false;
    constructor(host) {
        this.host = host;
        this.notice.hidden = true;
        this.notice.setAttribute("role", "status");
        this.reload.type = "button";
        this.reload.onclick = () => host.reload();
        this.notice.append(this.message, this.reload);
    }
    get needsReload() {
        return this.conflict || (!!this.state && this.state.content_hash !== this.host.displayedHash());
    }
    get displayedRecord() {
        return this.needsReload ? undefined : this.state;
    }
    get signedCount() {
        if (!this.state || this.needsReload || this.state.stale)
            return 0;
        return this.state.signers.filter(s => s.signed_at).length;
    }
    /** The retained record after its signed body changed, including its timestamps. */
    get invalidatedSigners() {
        return !this.needsReload && this.state?.stale ? this.state.signers : undefined;
    }
    async confirmSave() {
        let confirmed = 0;
        for (;;) {
            await this.load();
            if (this.needsReload)
                return null;
            const count = this.signedCount;
            if (count <= confirmed)
                return { count: confirmed, previouslyInvalid: this.invalidatedSigners };
            if (!confirm(`保存すると、記名押印済みの${count}人分が無効になり、署名は最初からやり直しになります。`))
                return null;
            confirmed = count;
        }
    }
    /** Compare the retained record after saving with what the reader agreed to. */
    saveNotice(before) {
        const invalidated = this.invalidatedSigners;
        if (!invalidated || JSON.stringify(invalidated) === JSON.stringify(before.previouslyInvalid))
            return "";
        const count = invalidated.filter(s => s.signed_at).length;
        return count > before.count ? `保存の処理中に別の画面で記名押印がありました。記名押印済みの${count}人分が無効になり、署名は最初からやり直しになります。` : "";
    }
    clear() {
        ++this.generation;
        this.state = undefined;
        this.conflict = this.wasDirty = this.choosingOrder = false;
        this.order = [];
        this.notice.hidden = true;
        this.element.replaceChildren();
    }
    async load() {
        const generation = ++this.generation;
        const state = await this.host.request();
        if (generation === this.generation && JSON.stringify(state) !== JSON.stringify(this.state))
            this.accept(state);
    }
    edited() {
        if (this.state && this.wasDirty !== this.host.dirty())
            this.render();
    }
    requireReload() {
        this.conflict = true;
        if (this.state)
            this.render();
        this.host.changed();
    }
    accept(state) {
        const known = this.state?.parties;
        if (!known || JSON.stringify(known) !== JSON.stringify(state.parties)) {
            this.order = state.parties.map(({ name }, party) => ({ party, name }));
        }
        this.state = state;
        this.render();
        this.host.changed();
    }
    async act(action) {
        const hash = this.host.displayedHash();
        if (this.busy || !hash || !this.state || this.needsReload || this.host.dirty())
            return false;
        ++this.generation;
        this.busy = true;
        this.element.inert = true;
        try {
            const state = await this.host.request({ ...action, content_hash: hash });
            if (hash !== this.host.displayedHash())
                return false;
            ++this.generation;
            this.accept(state);
            return true;
        }
        catch (e) {
            if (hash !== this.host.displayedHash())
                return false;
            if (e instanceof HttpError && e.status === 409)
                this.requireReload();
            else
                this.host.failed(e);
            return false;
        }
        finally {
            this.busy = false;
            this.element.inert = false;
            this.element.querySelector("h2")?.focus({ preventScroll: true });
        }
    }
    show(party) {
        document.getElementById("party-" + party)?.scrollIntoView({ block: "center", behavior: "smooth" });
    }
    place(party) {
        const link = element("button", (this.state?.parties[party]?.label ?? "") + "の欄", "place");
        link.type = "button";
        link.onclick = () => this.show(party);
        return link;
    }
    render() {
        const state = this.state;
        const dirty = this.wasDirty = this.host.dirty();
        this.notice.hidden = !this.needsReload && !dirty;
        this.reload.hidden = !this.needsReload;
        this.message.textContent = this.needsReload ? "この契約書は他の画面で更新されています。最新の本文を読み直してから署名してください。"
            : dirty ? `本文を変更中です。保存すると、記名押印済みの${this.signedCount}人分が無効になります。` : "";
        if (this.host.readOnly) {
            const message = state.stale ? "署名を始めた後に内容が変わったため、これまでの記録は無効です。" :
                !state.started ? "記名押印はまだ始まっていません。" :
                    state.signers.every(s => s.signed_at) ? "全員の記名押印がそろいました。" : "記名押印の途中です。";
            const list = element("ul", undefined, "steps");
            for (const signer of state.signers)
                list.append(element("li", signer.name + "　" +
                    (state.stale ? "無効" : signer.signed_at ? signed(signer.signed_at) : "未押印")));
            this.element.replaceChildren(element("h2", "記名押印の状態"), element("p", message), list);
            return;
        }
        const next = state.signers.findIndex(s => !s.signed_at);
        const showOrder = !state.started || (this.choosingOrder && this.needsReload);
        const title = element("h2", showOrder ? "署名の順番を決める" : state.stale ? "契約書が変わりました"
            : next < 0 ? "全員の記名押印がそろいました" : (next + 1) + "番目の署名");
        title.tabIndex = -1;
        const steps = element("ol", undefined, "steps");
        const noticeInPanel = this.element.contains(this.notice);
        this.element.replaceChildren(title, steps);
        if (noticeInPanel)
            steps.after(this.notice);
        if (showOrder)
            this.renderOrder(steps);
        else {
            steps.append(...state.signers.map((s, n) => {
                const item = element("li");
                const current = !state.stale && n === next;
                if (current)
                    item.setAttribute("aria-current", "step");
                if (!state.stale && s.signed_at)
                    item.dataset.state = "done";
                item.append(element("strong", s.name), this.place(s.party), element("span", state.stale ? "無効" : s.signed_at ? signed(s.signed_at) : current ? "この人の番です" : "順番待ち", "step-state"));
                return item;
            }));
            if (state.stale) {
                title.after(element("p", "署名を始めた後に内容が変わったため、これまでの記録は使えません。最初からやり直してください。"));
            }
            else if (next >= 0)
                this.renderSign(next);
            const reset = element("button", "最初からやり直す", "secondary");
            reset.type = "button";
            reset.disabled = dirty;
            reset.onclick = async () => {
                if (!this.needsReload) {
                    if (!confirm("これまでの記名押印の記録を消して、順番を決めるところからやり直しますか？"))
                        return;
                    await this.act({ action: "reset" });
                }
                if (this.needsReload) {
                    // Show the order form locally. The existing record belongs to the saved body.
                    this.choosingOrder = true;
                    this.render();
                    this.host.changed();
                }
            };
            this.element.append(reset);
        }
        this.element.append(element("p", "流れを確かめるための画面です。本人確認、相手への送付、法的な電子署名は行いません。記録は契約書と同じフォルダーに残り、PDF には入りません。", "limits"));
    }
    renderOrder(steps) {
        this.order.forEach((signer, n) => {
            const item = element("li");
            const label = this.state.parties[signer.party].label;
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
                    steps.ownerDocument.querySelector(".signing-panel h2")?.focus({ preventScroll: true });
                };
                item.append(up);
            }
            steps.append(item);
        });
        const start = element("button", "この順番で署名を始める", "primary");
        start.type = "button";
        start.disabled = this.host.dirty() || this.needsReload;
        start.onclick = () => this.act({ action: "start", signers: this.order });
        this.element.append(start);
    }
    renderSign(position) {
        const { name, party } = this.state.signers[position];
        const form = element("form", undefined, "sign-form");
        const agree = element("input");
        agree.type = "checkbox";
        agree.required = true;
        agree.disabled = this.host.dirty() || this.needsReload;
        const label = element("label");
        label.append(agree, "契約書の内容を確認し、合意します");
        const button = element("button", name + " として記名押印する", "primary");
        button.type = "submit";
        button.disabled = agree.disabled;
        form.append(label, button);
        form.onsubmit = async (e) => {
            e.preventDefault();
            if (await this.act({ action: "sign", position }))
                this.show(party);
        };
        this.element.append(form);
    }
}
