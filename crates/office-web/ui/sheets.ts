import {element} from "./dom.js";

type CellValue = {kind:"empty"} | {kind:"text" | "number" | "protected"; value:string} | {kind:"bool"; value:boolean};
type Kind = Exclude<CellValue["kind"], "protected">;
type Target = {kind:"table"; row_id:string; column_id:string} | {kind:"layout"; reference:string};
export interface CellEdit { sheet_id:string; target:Target; value:CellValue }
interface Column { id:string; name:string; type:string; formula:string|null; currency:string|null; values:string[]|null; editable:boolean }
interface Row { id:string; cells:Record<string, CellValue> }
type Table = {kind:"table"; columns:Column[]; rows:Row[]};
type Layout = {kind:"layout"; grid:{rows:number; columns:number}; cells:{ref:string; value:CellValue}[]};
export type Sheet = {id:string; name:string} & (Table | Layout | {kind:"unknown"; source_kind:string});

interface Cell { key:string; label:string; target:Target; original:CellValue; column?:Column }
const empty: CellValue = {kind:"empty"};
const kinds: Record<Kind,string> = {text:"文字列", number:"数値", bool:"真偽値", empty:"空セル"};
const selection = new Map<string,string>();

function display(value: CellValue): string {
  switch (value.kind) {
    case "empty": return "空セル";
    case "text": return value.value === "" ? "空文字列" : value.value;
    case "bool": return value.value ? "true" : "false";
    default: return value.value;
  }
}
function options(items: [string,string][], selected: string): HTMLSelectElement {
  const select = element("select");
  items.forEach(([value, label]) => {
    const option = element("option",label);
    option.value = value;
    select.append(option);
  });
  select.value = selected;
  return select;
}
function labeled(caption: string, control: HTMLElement): HTMLLabelElement {
  const label = element("label",caption);
  label.append(control);
  return label;
}
function allowedKinds(col?: Column): Kind[] {
  if (!col) return ["text","number","bool","empty"];
  if (col.type === "number" || col.type === "currency") return ["number","empty"];
  return col.type === "bool" ? ["bool","empty"] : ["text","empty"];
}
function initialValue(kind: Kind, col?: Column): CellValue {
  switch (kind) {
    case "empty": return empty;
    case "bool": return {kind,value:false};
    case "text": return {kind,value:col?.type === "enum" ? col.values?.[0] ?? "" : ""};
    case "number": return {kind,value:""};
  }
}

function editPanel(panel: HTMLFieldSetElement, cell: Cell, current: CellValue, update: (v:CellValue)=>void): void {
  const col = cell.column;
  const allowed = allowedKinds(col);
  const kind = options(allowed.map(k => [k,kinds[k]]),current.kind);
  kind.id = cell.key + "-kind";
  kind.addEventListener("change", () => {
    const next = kind.value === cell.original.kind ? cell.original : initialValue(kind.value as Kind,col);
    update(next);
    editPanel(panel,cell,next,update);
    document.getElementById(kind.id)?.focus();
  });
  panel.replaceChildren(element("legend",cell.label),labeled("値の種類",kind));
  if (current.kind === "empty" || current.kind === "protected") return;
  let field: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;
  if (current.kind === "bool") {
    field = options([["true","true"],["false","false"]],String(current.value));
  } else if (col?.type === "enum") {
    field = options((col.values ?? []).map(v => [v,v]),String(current.value));
  } else if (current.kind === "number") {
    field = element("input");
    field.type = "text";
    field.inputMode = "decimal";
    field.value = current.value;
  } else {
    field = element("textarea");
    field.rows = 2;
    field.value = current.value;
  }
  field.id = cell.key + "-value";
  field.addEventListener(field instanceof HTMLSelectElement ? "change" : "input", () => {
    update(current.kind === "bool" ? {kind:"bool",value:field.value === "true"} : {kind:current.kind,value:field.value});
  });
  const caption = col?.type === "datetime" ? "値（RFC 3339）" : col?.type === "date" ? "値（YYYY-MM-DD）" : "値";
  panel.append(labeled(caption,field));
}

export function sheetSection(sheet: Sheet, editing: boolean, drafts: Map<string,CellEdit>, dirty: ()=>void): HTMLElement {
  const root = element("section",undefined,"sheet-section");
  root.id = "sheet-" + sheet.id;
  root.append(element("h2",sheet.name));
  if (sheet.kind === "unknown") {
    root.append(element("p","未対応のシート種別 · " + sheet.source_kind,"protected"));
    return root;
  }
  const wrap = element("div",undefined,"table-wrap");
  const grid = element("table",undefined,"sheet-grid");
  const panel = element("fieldset",undefined,"cell-panel");
  panel.id = root.id + "-editor";
  panel.hidden = true;
  panel.addEventListener("keydown", event => {
    if (event.key === "Escape" && !event.isComposing) {
      event.preventDefault();
      document.getElementById(selection.get(sheet.id) ?? "")?.focus();
    }
  });
  grid.setAttribute("aria-label",sheet.name);
  const head = grid.createTHead().insertRow(), body = grid.createTBody();
  function header(label: string): HTMLTableCellElement {
    const th = element("th",label);
    th.scope = "col"; head.append(th);
    return th;
  }
  function rowHeading(tr: HTMLTableRowElement, label: string): void {
    const th = element("th",label);
    th.scope = "row"; tr.append(th);
  }
  function draw(td: HTMLTableCellElement, cell: Cell): void {
    let value = drafts.get(cell.key)?.value ?? cell.original;
    const col = cell.column;
    if (col && (col.formula !== null || col.type === "formula")) {
      td.append(element("span",value.kind === "empty" ? "未評価" : "保存値 " + display(value),"formula-state"));
      return;
    }
    if (value.kind === "protected") {
      const details = element("details");
      details.append(element("summary","構造化セル"),element("pre",value.value));
      td.append(details);
      return;
    }
    if (!editing || col?.editable === false) {
      const formula = !col && value.kind === "text" && value.value.startsWith("=");
      td.append(element(formula ? "code" : "span",display(value),value.kind === "empty" ? "formula-state" : undefined));
      return;
    }
    const button = element("button",display(value),"cell-button");
    button.type = "button";
    button.id = cell.key;
    button.setAttribute("aria-controls",panel.id);
    const describe = () => {
      button.textContent = display(value);
      button.setAttribute("aria-label",cell.label + "、" + display(value) + "を編集");
      button.toggleAttribute("data-changed",drafts.has(cell.key));
    };
    function open(focus: boolean): void {
      grid.querySelector('[aria-pressed="true"]')?.setAttribute("aria-pressed","false");
      button.setAttribute("aria-pressed","true");
      selection.set(sheet.id,cell.key);
      panel.hidden = false;
      editPanel(panel,cell,value,next => {
        value = next;
        const same = next.kind === cell.original.kind && (!("value" in next) || ("value" in cell.original && next.value === cell.original.value));
        if (same) drafts.delete(cell.key);
        else drafts.set(cell.key,{sheet_id:sheet.id,target:cell.target,value:next});
        describe(); dirty();
      });
      if (focus) (document.getElementById(cell.key + "-value") ?? document.getElementById(cell.key + "-kind"))?.focus();
    }
    button.setAttribute("aria-pressed","false");
    button.addEventListener("click",() => open(true));
    describe();
    td.append(button);
    if (selection.get(sheet.id) === cell.key) open(false);
  }
  if (sheet.kind === "table") {
    header("行");
    for (const c of sheet.columns) {
      const th = header(c.name);
      if (c.currency) th.append(element("small",c.currency));
      if (c.formula !== null) th.append(element("code",c.formula));
    }
    sheet.rows.forEach((row, i) => {
      const tr = body.insertRow();
      rowHeading(tr,String(i + 1));
      for (const c of sheet.columns) draw(tr.insertCell(),{
        key:"cell-" + sheet.id + "-" + row.id + "-" + c.id, label:sheet.name + "・" + (i+1) + "行目・" + c.name,
        original:row.cells[c.id] ?? empty, column:c, target:{kind:"table",row_id:row.id,column_id:c.id}
      });
    });
  } else {
    root.append(element("p","帳票レイアウト · " + sheet.grid.columns + "列 × " + sheet.grid.rows + "行","section-meta"));
    header("セル"); header("値");
    for (const c of sheet.cells) {
      const tr = body.insertRow();
      rowHeading(tr,c.ref);
      draw(tr.insertCell(),{key:"cell-" + sheet.id + "-" + encodeURIComponent(c.ref),label:sheet.name + "・" + c.ref,
        original:c.value,target:{kind:"layout",reference:c.ref}});
    }
  }
  wrap.append(grid);
  root.append(wrap,panel);
  return root;
}
