export function element(tag, text, cls) {
    const el = document.createElement(tag);
    if (text !== undefined)
        el.textContent = text;
    if (cls)
        el.className = cls;
    return el;
}
