import {desktop, element} from "./dom.js";

export interface Inline {
  t: string; text?: string; marks?: string[]; base?: string; ruby?: string;
  href?: string; content?: Inline[]; alt?: string; name?: string; target?: string; markdown?: string;
}
export interface Block {
  id: string; type: string; attrs?: Record<string, unknown>;
  content?: Inline[]; children?: Block[]; markdown?: string;
}
export interface Slide {
  id: string; title?: string; layout: string; hidden?: boolean; notes: string;
  notes_blocks?: Block[]; blocks: {role: string; items: Block[]}[];
}
interface Size { width: number; height: number }
interface Placeholder { role: string; box: {x: number; y: number; w: number; h: number} }
export interface SlideDeck {
  slides: Slide[]; size: Size; layout_reference: Size;
  typography: Record<string, number>;
  images: Record<string, string>;
  layouts: {name: string; placeholders: Placeholder[]}[];
}
type Field = "title" | "notes";
interface Host {
  text(slide: Slide, field: Field): string;
  change(action:"add"|"delete"|"up"|"down",slide:Slide,index:number):void;
  field(slide: Slide, field: Field, label: string): DocumentFragment;
  block(block: Block, editable: boolean): HTMLElement;
}

const roles = new Map(Object.entries({title:"題名", subtitle:"副題", body:"本文", left:"左の欄", right:"右の欄", image:"画像"}));
const roleName = (role: string) => roles.get(role) ?? role;
function control(name: string, click: () => void): HTMLButtonElement {
  const b = element("button", name);
  b.type = "button";
  b.onclick = click;
  return b;
}

/** The main slide and its thumbnails share the file's resolved geometry. */
export class SlidePresenter {
  private deck!: SlideDeck;
  private layouts = new Map<string, Placeholder[]>();
  private index = 0;
  private wanted?: {id?:string;index:number};
  private tools=element("div",undefined,"edit-tools slide-tools");
  private slideButtons:HTMLButtonElement[]=[];
  prefer(id:string|undefined,index:number):void { this.wanted={id,index}; }
  private editing = false;
  private previous = control("前へ", () => this.move(-1));
  private next = control("次へ", () => this.move(1));
  private where = element("span", undefined, "deck-position");
  private play = control("全画面再生", () => this.startPlayback());
  private player = element("dialog", undefined, "deck-player");
  private playIndex = 0;
  private fullscreen = false;
  private picker = element("select");
  private page = element("section", undefined, "deck-page");
  private surface = element("div", undefined, "deck-surface");
  private frame!: HTMLElement;
  private warning = element("p", "欄から文字がはみ出しています。全文を確認して、このまま保存できます。", "deck-warning");
  private sizes = new ResizeObserver(() => this.measure());
  private pending = 0;

  constructor(private readonly host: Host, private readonly rail: HTMLElement,
      private readonly stage: HTMLElement, private readonly phone: MediaQueryList) {
    for(const [label,action] of [["追加","add"],["削除","delete"],["上へ","up"],["下へ","down"]] as const){
      const b=control(label,()=>this.host.change(action,this.deck.slides[this.index],this.index));
      b.setAttribute("aria-label","スライドを"+({add:"追加",delete:"削除",up:"上へ",down:"下へ"} as const)[action]);
      this.slideButtons.push(b);this.tools.append(b);
    }
    this.tools.setAttribute("role","group");this.tools.setAttribute("aria-label","スライドの操作");
    this.play.className = "deck-play";
    this.player.setAttribute("aria-label", "スライドの全画面再生");
    this.player.addEventListener("click", event => {
      if ((event.target as Element).closest("button")) return;
      event.preventDefault();
      this.playStep(1);
    });
    this.player.addEventListener("keydown", event => {
      const step = ["ArrowLeft","ArrowUp","PageUp"].includes(event.key) ? -1
        : [" ","ArrowRight","ArrowDown","PageDown"].includes(event.key) ? 1 : 0;
      if (!step && event.key !== "Escape") return;
      event.stopPropagation();
      event.preventDefault();
      if (step) this.playStep(step); else this.player.close();
    });
    this.player.addEventListener("close", () => {
      if (desktop) void desktop.invoke("presentation_window",{active:false}).catch(()=>{});
      if (this.fullscreen && document.fullscreenElement) void document.exitFullscreen().catch(() => {});
      this.fullscreen = false;
      this.select(this.playIndex);
      this.play.focus();
    });
    document.addEventListener("fullscreenchange", () => {
      if (this.fullscreen && !document.fullscreenElement && this.player.open) this.player.close();
    });
    this.previous.setAttribute("aria-label", "前へ");
    this.next.setAttribute("aria-label", "次へ");
    this.picker.setAttribute("aria-label", "スライド一覧");
    this.picker.onchange = () => this.select(this.picker.selectedIndex);
    this.where.setAttribute("aria-live", "polite");
    this.surface.setAttribute("role", "region");
    this.surface.setAttribute("aria-label", "スライド");
    this.page.addEventListener("input", () => {
      if (!this.pending) this.pending = requestAnimationFrame(() => {
        this.pending = 0;
        this.refreshPreview();
      });
    });
  }

  first(): void { this.index = 0; this.wanted={index:0}; }

  load(deck: SlideDeck, editing: boolean): void {
    const selected=this.wanted ?? {id:this.deck?.slides[this.index]?.id,index:this.index};
    const match=deck.slides.findIndex(s=>s.id===selected.id);
    this.index=match>=0 ? match:selected.index;
    this.wanted=undefined;
    this.deck = deck;
    this.editing = editing;
    this.layouts.clear();
    for (const layout of deck.layouts) {
      if (!this.layouts.has(layout.name)) this.layouts.set(layout.name, layout.placeholders);
    }
    this.sizes.disconnect();
    this.index = Math.min(this.index, Math.max(0, deck.slides.length - 1));
    this.rail.replaceChildren();
    this.picker.replaceChildren();
    for (const [i, slide] of deck.slides.entries()) {
      const thumb = element("div", undefined, "deck-thumb");
      const button = control("", () => this.select(i));
      button.append(element("span", String(i + 1), "deck-number"), element("span", undefined, "deck-caption"));
      if (slide.hidden) button.append(element("span", "非表示", "deck-hidden"));
      thumb.append(this.canvas(slide, false, true), button);
      this.rail.append(thumb);
      this.picker.append(element("option"));
      this.caption(i);
    }
    if (!deck.slides.length) {
      this.stage.replaceChildren(element("p", "スライドはありません。"));
      return;
    }
    const nav = element("nav", undefined, "deck-nav");
    nav.setAttribute("aria-label", "スライドの切り替え");
    nav.append(this.previous, this.where, this.picker, this.next,
      element("span", "PageUp／PageDown でも切り替え", "deck-keys"));
    this.play.disabled = !deck.slides.some(slide => !slide.hidden);
    nav.append(this.play);
    this.tools.hidden=!editing;
    this.stage.replaceChildren(nav, this.page);
    if(this.phone.matches)nav.before(this.tools);else this.rail.before(this.tools);
    this.select(this.index);
  }

  move(step: number): void {
    const index = this.index + step;
    if (index >= 0 && index < this.deck.slides.length) this.select(index);
  }

  private async startPlayback(): Promise<void> {
    this.playIndex = this.deck.slides[this.index].hidden
      ? this.deck.slides.findIndex(slide => !slide.hidden) : this.index;
    if (this.playIndex < 0 || this.player.open || this.play.disabled) return;
    this.play.disabled = true;
    if (!this.player.isConnected) document.body.append(this.player);
    this.drawPlayback();
    // Place the modal above the native fullscreen element in the top layer.
    try {
      if (desktop) {
        await desktop.invoke("presentation_window",{active:true});
      } else if (document.fullscreenEnabled && !document.fullscreenElement) {
        await document.documentElement.requestFullscreen();
        this.fullscreen = true;
      }
    } catch { /* The dialog also fills an ordinary browser window. */ }
    this.play.disabled = false;
    this.player.showModal();
    this.player.focus();
  }

  private playStep(step: number): void {
    let i = this.playIndex + step;
    while (this.deck.slides[i]?.hidden) i += step;
    if (!this.deck.slides[i]) return;
    this.playIndex = i;
    this.drawPlayback();
  }

  private drawPlayback(): void {
    const slide = this.deck.slides[this.playIndex];
    const canvas = this.canvas(slide, false, false);
    canvas.querySelectorAll("[id]").forEach(node => node.removeAttribute("id"));
    canvas.dataset.playIndex = String(this.playIndex);
    const close = control("再生を終了", () => this.player.close());
    close.className = "play-exit";
    this.player.replaceChildren(canvas, close);
  }

  private caption(i: number): void {
    const slide = this.deck.slides[i];
    const title = this.host.text(slide, "title") || "無題のスライド";
    const thumb = this.rail.children[i];
    thumb.querySelector(".deck-caption")!.textContent = title;
    const label = "スライド " + (i + 1) + " / " + this.deck.slides.length + "　" + title + (slide.hidden ? "（非表示）" : "");
    this.picker.options[i].text = label;
    thumb.querySelector("button")!.setAttribute("aria-label", label);
  }

  private select(index: number): void {
    this.sizes.disconnect();
    if (this.pending) {
      cancelAnimationFrame(this.pending);
      this.pending = 0;
      this.updateThumb(this.index);
    }
    this.rail.children[this.index]?.querySelector("button")?.removeAttribute("aria-current");
    this.index = index;
    this.slideButtons[1].disabled=this.deck.slides.length<=1;
    this.slideButtons[2].disabled=index===0;this.slideButtons[3].disabled=index===this.deck.slides.length-1;
    this.rail.children[index].querySelector("button")!.setAttribute("aria-current", "page");
    this.picker.selectedIndex = index;
    this.previous.disabled = index === 0;
    this.next.disabled = index === this.deck.slides.length - 1;
    const slide = this.deck.slides[index];
    this.where.textContent = "スライド " + (index + 1) + " / " + this.deck.slides.length + (slide.hidden ? "（非表示）" : "");
    const onPhone = this.editing && this.phone.matches;
    this.frame = this.canvas(slide, this.editing && !onPhone, onPhone);
    this.frame.dataset.slideCanvas = "";
    this.page.id = "slide-" + slide.id;
    this.surface.replaceChildren(this.frame);
    this.page.replaceChildren(this.surface);
    const places = this.layouts.get(slide.layout);
    if (!places) this.page.append(element("p", "レイアウト『" + slide.layout + "』は未対応のため簡易表示", "deck-info"));
    if (this.editing && !onPhone) this.page.append(element("p", "欄をクリックすると、スライドの上で直せます。", "deck-info"));
    this.warning.hidden = true;
    this.page.append(this.warning);

    // Named layouts need not allocate a box for every piece of document content.
    const used = new Set(places?.map(p => p.role));
    const fields = element("section", undefined, "deck-fields");
    if (onPhone || (places?.length && !used.has("title") && (this.editing || this.host.text(slide, "title")))) {
      fields.append(this.title(slide, this.editing));
    }
    for (const group of slide.blocks) {
      if (onPhone || (places?.length && !used.has(group.role))) {
        fields.append(element("h3", roleName(group.role)), ...group.items.map(b => this.host.block(b, this.editing)));
      }
    }
    if (onPhone) {
      const title = fields.querySelector(".deck-title label");
      if (title) title.textContent = "題名";
      let n = 0;
      for (const label of fields.querySelectorAll("label")) {
        if (label !== title) label.textContent = "本文 " + (++n) + "（" + label.textContent + "）";
      }
    }
    if (fields.childElementCount) this.page.append(fields);
    const notes = element("section", undefined, "deck-notes");
    notes.append(element("h3", "発表者ノート"));
    if (this.editing) notes.append(this.host.field(slide, "notes", this.label("ノート")));
    else notes.append(element("p", this.host.text(slide, "notes")));
    notes.append(...(slide.notes_blocks ?? []).map(b => this.host.block(b, this.editing)));
    this.page.append(notes);
    this.observe();
  }

  private label(field: string): string { return "スライド " + (this.index + 1) + " の" + field; }

  private title(slide: Slide, edit: boolean): HTMLElement {
    const title = element(edit ? "div" : "h2", undefined, "deck-title");
    if (edit) title.append(this.host.field(slide, "title", this.label("タイトル")));
    else title.textContent = this.host.text(slide, "title");
    return title;
  }

  private canvas(slide: Slide, editable: boolean, preview: boolean): HTMLElement {
    const frame = element("div", undefined, "deck-canvas");
    const {size, layout_reference: ref} = this.deck;
    frame.style.aspectRatio = size.width + " / " + size.height;
    frame.style.setProperty("--deck-ratio", String(size.width / size.height));
    frame.style.setProperty("--logical-px", (100 / size.width) + "cqw");
    for (const [name, value] of Object.entries(this.deck.typography)) {
      frame.style.setProperty("--slide-" + name.replace(/_/g, "-"), String(value));
    }
    frame.dataset.layout = slide.layout;
    frame.classList.toggle("deck-edit", editable);
    const places = this.layouts.get(slide.layout);
    if (places?.length) {
      const represented = new Set<string>();
      for (const {role, box} of places) {
        const slot = element("div", undefined, "deck-box");
        slot.dataset.role = role;
        slot.dataset.label = roleName(role);
        slot.style.left = (100 * box.x / ref.width) + "%";
        slot.style.top = (100 * box.y / ref.height) + "%";
        slot.style.width = (100 * box.w / ref.width) + "%";
        slot.style.height = (100 * box.h / ref.height) + "%";
        const content = element("div", undefined, "deck-content");
        // Repeated boxes mirror the first editor for a role.
        const repeat = represented.has(role);
        content.append(this.roleContent(slide, role, editable && !repeat));
        if (repeat) {
          slot.dataset.mirror = "";
          this.passive(content);
        }
        represented.add(role);
        slot.append(content);
        frame.append(slot);
      }
    } else {
      const flow = element("div", undefined, "deck-flow");
      flow.append(this.title(slide, editable));
      const body = element("div", undefined, "deck-content");
      for (const group of slide.blocks) body.append(...group.items.map(b => this.host.block(b, editable)));
      flow.append(body);
      frame.append(flow);
    }
    if (preview) this.passive(frame);
    return frame;
  }

  private roleContent(slide: Slide, role: string, editable: boolean): DocumentFragment {
    const content = document.createDocumentFragment();
    if (role === "title") content.append(this.title(slide, editable));
    for (const group of slide.blocks) {
      if (group.role === role) content.append(...group.items.map(b => this.host.block(b, editable)));
    }
    return content;
  }

  private passive(preview: HTMLElement): void {
    preview.inert = true;
    preview.setAttribute("aria-hidden", "true");
    preview.querySelectorAll("[id]").forEach(el => el.removeAttribute("id"));
  }

  private updateThumb(i: number): void {
    const thumb = this.rail.children[i];
    if (!thumb) return;
    thumb.firstElementChild!.replaceWith(this.canvas(this.deck.slides[i], false, true));
    this.caption(i);
  }

  private refreshPreview(): void {
    this.updateThumb(this.index);
    if (this.editing && this.phone.matches) {
      const updated = this.canvas(this.deck.slides[this.index], false, true);
      updated.dataset.slideCanvas = "";
      this.frame.replaceWith(updated);
      this.frame = updated;
      this.observe();
    } else {
      for (const slot of this.frame.querySelectorAll<HTMLElement>("[data-mirror]")) {
        const content = slot.querySelector<HTMLElement>(".deck-content")!;
        content.replaceChildren(this.roleContent(this.deck.slides[this.index], slot.dataset.role!, false));
        this.passive(content);
      }
      this.measure();
    }
  }

  private observe(): void {
    this.sizes.disconnect();
    this.sizes.observe(this.frame);
    this.frame.querySelectorAll(".deck-content, .deck-flow").forEach(node => this.sizes.observe(node));
    this.measure();
  }

  private measure(): void {
    const frame = this.frame;
    if (!frame?.isConnected) return;
    if (!CSS.supports("field-sizing", "content")) {
      frame.querySelectorAll("textarea").forEach(field => {
        field.style.height = "auto";
        field.style.height = field.scrollHeight + "px";
      });
    }
    const bounds = frame.getBoundingClientRect();
    let {left, right, top, bottom} = bounds;
    let overflowing = false;
    for (const slot of frame.querySelectorAll<HTMLElement>(".deck-box, .deck-flow")) {
      const content = slot.querySelector<HTMLElement>(".deck-content")!;
      const area = slot.classList.contains("deck-flow") ? bounds : slot.getBoundingClientRect();
      const box = content.getBoundingClientRect();
      const over = box.bottom > area.bottom + 1 || content.scrollWidth > slot.clientWidth + 1;
      slot.toggleAttribute("data-overflow", over);
      let badge = slot.querySelector<HTMLElement>(".deck-over");
      if (over && !badge) {
        badge = element("span", "はみ出し", "deck-over");
        slot.append(badge);
      } else if (!over) badge?.remove();
      overflowing ||= over;
      const tag = badge?.isConnected ? badge.getBoundingClientRect() : box;
      left = Math.min(left, area.left, box.left, tag.left);
      right = Math.max(right, area.right, box.left + content.scrollWidth, tag.right);
      top = Math.min(top, area.top, box.top);
      bottom = Math.max(bottom, area.bottom, box.bottom, tag.bottom);
    }
    // The file may put a box beyond either paper edge. Keep the page at device
    // width and allow that part of the slide to be reached inside this region.
    const inset = Math.ceil(bounds.left - left);
    const atPaperEdge = Math.abs(this.surface.scrollLeft - (parseFloat(frame.style.marginLeft) || 0)) < 1;
    frame.style.marginLeft = inset + "px";
    frame.style.marginTop = Math.ceil(bounds.top - top) + "px";
    const wide = right - left > this.surface.clientWidth + 1;
    this.surface.toggleAttribute("data-wide", wide);
    this.surface.tabIndex = wide ? 0 : -1;
    if (wide && atPaperEdge) this.surface.scrollLeft = inset;
    frame.style.marginBottom = Math.ceil(Math.max(0, bottom - bounds.bottom)) + "px";
    this.warning.hidden = !overflowing;
  }
}
