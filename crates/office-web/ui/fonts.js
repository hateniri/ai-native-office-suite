const families = [["Office Gothic", "NotoSansCJKjp"], ["Office Mincho", "NotoSerifCJKjp"]];
/** Wait for the actual bundled faces, even when a machine has identically named OS fonts. */
export async function loadBodyFonts(read) {
    await Promise.all(families.flatMap(([family, prefix]) => ["Regular", "Bold"].map(async (weight) => {
        const file = prefix + "-" + weight + ".otf";
        const source = read ? await read(file) : 'url("/fonts/' + file + '") format("opentype")';
        const face = new FontFace(family, source, { weight: weight === "Bold" ? "700" : "400", display: "block" });
        document.fonts.add(await face.load());
    })));
    await document.fonts.ready;
    document.documentElement.dataset.bodyFonts = "ready";
}
