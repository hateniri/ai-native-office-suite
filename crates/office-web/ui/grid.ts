// Addressing, movement and typed input for the sheet grid. No DOM access here.
export type CellValue = {kind:"empty"} | {kind:"text" | "number" | "protected"; value:string} | {kind:"bool"; value:boolean};
export interface Position { row:number; column:number }
export interface Size { rows:number; columns:number }
export interface ColumnType { type:string; currency?:string | null; values?:string[] | null }
export type Parsed = {value:CellValue} | {error:string};

export function columnLetters(index: number): string {
  let letters = "";
  for (let n = index + 1; n > 0; n = Math.floor((n - 1) / 26)) letters = String.fromCharCode(65 + (n - 1) % 26) + letters;
  return letters;
}
export function address(at: Position): string {
  return columnLetters(at.column) + (at.row + 1);
}
export function parseAddress(reference: string): Position | undefined {
  const match = /^([A-Z]+)([1-9]\d*)$/.exec(reference.toUpperCase());
  if (!match) return undefined;
  let column = 0;
  for (const letter of match[1]) column = column * 26 + letter.charCodeAt(0) - 64;
  return {row:Number(match[2]) - 1, column:column - 1};
}

const clamp = (n: number, count: number): number => Math.max(0, Math.min(n, count - 1));
/** Arrow-key movement stops at the edges. */
export function moveBy(at: Position, rows: number, columns: number, size: Size): Position {
  return {row:clamp(at.row + rows, size.rows), column:clamp(at.column + columns, size.columns)};
}
/** Tab continues on the neighboring row; undefined means that it leaves the grid. */
export function tabFrom(at: Position, backwards: boolean, size: Size): Position | undefined {
  const next = at.row * size.columns + at.column + (backwards ? -1 : 1);
  if (next < 0 || next >= size.rows * size.columns) return undefined;
  return {row:Math.floor(next / size.columns), column:next % size.columns};
}

/** A number typed on a Japanese keyboard, as a JSON literal. Digits are never rounded. */
export function numberLiteral(text: string): string | undefined {
  let s = text.normalize("NFKC").trim().replace(/^[ー−‐–]/,"-").replace(/^([-+]?)[¥\\]\s*/,"$1").replace(/^¥-/,"-").replace(/\s*円$/,"");
  if (/^[-+]?\d{1,3}(,\d{3})+(\.\d+)?$/.test(s)) s = s.replaceAll(",","");
  const match = /^([-+]?)(\d*)(\.\d+)?([eE][-+]?\d+)?$/.exec(s);
  if (!match || (!match[2] && !match[3])) return undefined;
  return (match[1] === "-" ? "-" : "") + (match[2].replace(/^0+(?=\d)/,"") || "0") + (match[3] ?? "") + (match[4] ?? "");
}

export function choices(column?: ColumnType): string[] | undefined {
  if (column?.type === "enum") return column.values ?? [];
  return column?.type === "bool" ? ["true","false"] : undefined;
}

/** What a person types, in terms of the column type. Layout cells infer the type. */
export function parseInput(text: string, column?: ColumnType): Parsed {
  if (text === "") return {value:{kind:"empty"}};
  if (!column) {
    if (text.startsWith("'")) return {value:{kind:"text",value:text.slice(1)}};
    if (/^\s*[=＝]/.test(text)) return {value:{kind:"text",value:text.replace(/^(\s*)＝/,"$1=")}};
    if (/^(true|false)$/i.test(text)) return {value:{kind:"bool",value:text.toLowerCase() === "true"}};
    const number = numberLiteral(text);
    // Codes such as 0120 keep their leading zero as text.
    if (number !== undefined && !/^[-+]?0\d/.test(text.normalize("NFKC").trim())) return {value:{kind:"number",value:number}};
    return {value:{kind:"text",value:text}};
  }
  const options = choices(column);
  if (options) {
    const typed = text.normalize("NFKC").trim().toLowerCase();
    const same = (v: string) => v.normalize("NFKC").toLowerCase();
    const exact = options.find(v => v === text) ?? options.find(v => same(v) === typed);
    const near = options.filter(v => same(v).startsWith(typed));
    const choice = exact ?? (near.length === 1 ? near[0] : undefined);
    if (choice === undefined) return {error:"「" + options.join("」「") + "」から選んでください。"};
    return {value:column.type === "bool" ? {kind:"bool",value:choice === "true"} : {kind:"text",value:choice}};
  }
  switch (column.type) {
    case "number":
    case "currency": {
      const value = numberLiteral(text);
      if (value === undefined) return {error:/^\s*[=＝]/.test(text) ? "表の数式は列ごとに設定します。このセルには数値を入力してください。" : "数値を入力してください。"};
      if (column.type === "currency" && !/^-?\d+$/.test(value)) return {error:"金額は整数で入力してください。"};
      return {value:{kind:"number",value}};
    }
    case "date": {
      const match = /^(\d{4})[-/年.](\d{1,2})[-/月.](\d{1,2})日?$/.exec(text.normalize("NFKC").trim());
      const value = match && [match[1],match[2].padStart(2,"0"),match[3].padStart(2,"0")].join("-");
      if (!value || Number.isNaN(Date.parse(value)) || new Date(value).toISOString().slice(0,10) !== value)
        return {error:"実在する日付を 2026-12-14 のように入力してください。"};
      return {value:{kind:"text",value}};
    }
    default: return {value:{kind:"text",value:text}};
  }
}

/** The text placed in an editor. Parsing it again returns the same value. */
export function sourceText(value: CellValue, column?: ColumnType): string {
  if (value.kind === "empty") return "";
  if (value.kind !== "text" || column || value.value === "") return String(value.value);
  const again = parseInput(value.value);
  return "value" in again && again.value.kind === "text" && again.value.value === value.value ? value.value : "'" + value.value;
}
export function sameValue(a: CellValue, b: CellValue): boolean {
  return a.kind === b.kind && ("value" in a ? a.value : undefined) === ("value" in b ? b.value : undefined);
}

export function rectangle(a: Position, b: Position) {
  return {top:Math.min(a.row,b.row), bottom:Math.max(a.row,b.row),
    left:Math.min(a.column,b.column), right:Math.max(a.column,b.column)};
}

/** TSV uses spreadsheet quoting so that tabs, double quotes and line breaks round-trip. */
export function clipboardText(rows: string[][]): string {
  return rows.map((row, i) => row.map(value => (/["\t\r\n]/.test(value) ||
    (value === "" && rows.length > 1 && i === rows.length - 1 && row.length === 1)) ?
    '"' + value.replaceAll('"','""') + '"' : value).join("\t")).join("\n");
}

export function clipboardRows(source: string): string[][] | undefined {
  const text = source.replace(/\r\n?/g,"\n");
  const rows: string[][] = [];
  let row: string[] = [], cell = "", quoted = false, closed = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quoted) {
      if (ch !== '"') cell += ch;
      else if (text[i+1] === '"') { cell += '"'; i++; }
      else { quoted = false; closed = true; }
    } else if (ch === "\t" || ch === "\n") {
      row.push(cell); cell = ""; closed = false;
      if (ch === "\n") { rows.push(row); row = []; }
    } else if (closed) return undefined;
    else if (ch === '"' && !cell) quoted = true;
    else cell += ch;
  }
  if (quoted) return undefined;
  if (row.length || cell || closed || !text.endsWith("\n")) { row.push(cell); rows.push(row); }
  return rows.length && rows.every(r => r.length === rows[0].length) ? rows : undefined;
}

export function pasteArea(a: Position, b: Position, matrix: string[][], size: Size) {
  const {top,bottom,left,right} = rectangle(a,b);
  const height = matrix.length, width = matrix[0]?.length;
  if (!width || !matrix.every(row => row.length === width)) return undefined;
  const rows = Math.max(bottom-top+1,height), columns = Math.max(right-left+1,width);
  if (rows*columns > 1000 || top+rows > size.rows || left+columns > size.columns ||
      rows % height || columns % width) return undefined;
  return {top,left,rows,columns};
}

/** Allocate an ID once so previews and the subsequent save address the same object. */
export function newSheetId(): string {
  let value = BigInt(Date.now());
  for (const byte of crypto.getRandomValues(new Uint8Array(10))) value = (value << 8n) | BigInt(byte);
  const digits = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
  let id = "";
  for (let i = 0; i < 26; i++) { id = digits[Number(value & 31n)] + id; value >>= 5n; }
  return id;
}
