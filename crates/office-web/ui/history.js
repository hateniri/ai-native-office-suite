/** A text session has one address even when it spans many input events. */
function textValue(edit) {
    if (!edit)
        return;
    if ("op" in edit && edit.op === "set_title" && "title" in edit && typeof edit.title === "string")
        return ["title", edit.title];
    if (!("text" in edit) || typeof edit.text !== "string")
        return;
    if ("block_id" in edit && "inline_path" in edit && "part" in edit)
        return [JSON.stringify([edit.block_id, edit.inline_path, edit.part]), edit.text];
    if ("slide_id" in edit && "field" in edit)
        return [JSON.stringify([edit.slide_id, edit.field]), edit.text];
}
export class EditHistory {
    items = [];
    cursor = 0;
    saved = 0;
    // Branching and the 100-item limit can leave unsaved edits before the cursor.
    prefix = [];
    get canUndo() { return this.cursor > 0; }
    get canRedo() { return this.cursor < this.items.length; }
    get dirty() { return this.cursor !== this.saved || this.prefix.length > 0; }
    plan(at) {
        const steps = [{ edits: this.prefix }];
        if (at >= this.saved) {
            for (const item of this.items.slice(this.saved, at))
                steps.push({ edits: item.forward, item, forward: true });
        }
        else {
            for (const item of this.items.slice(at, this.saved).reverse())
                steps.push({ edits: item.inverse, item, forward: false });
        }
        return steps;
    }
    pending(move = 0) {
        return this.plan(this.cursor + move).flatMap(step => step.edits);
    }
    record(forward, inverse, textInverse) {
        if (this.saved > this.cursor) {
            this.prefix = this.pending();
            this.saved = this.cursor;
        }
        this.items.splice(this.cursor);
        this.items.push({ forward, inverse, textInverse });
        this.cursor++;
        if (this.items.length > 100) {
            const oldest = this.items.shift();
            if (this.saved)
                this.saved--;
            else
                this.prefix.push(...oldest.forward);
            this.cursor--;
        }
        // Typing the original text back by hand also restores a signed document.
        if (textInverse && !this.prefix.length && this.textMatchesSaved(this.items.slice(this.saved, this.cursor)))
            this.checkpoint();
    }
    /** Flash neither an unsaved warning nor a hidden seal when a draft restores the saved text. */
    dirtyWithText(forward, before) {
        if (this.prefix.length || this.cursor < this.saved)
            return true;
        const draft = { forward: [forward], inverse: [before], textInverse: before };
        return !this.textMatchesSaved([...this.items.slice(this.saved, this.cursor), draft]);
    }
    textMatchesSaved(items) {
        const fields = new Map();
        for (const item of items) {
            const before = textValue(item.textInverse), after = textValue(item.forward[0]);
            if (!before || !after || item.forward.length !== 1 || before[0] !== after[0])
                return false;
            const [key, value] = after;
            fields.set(key, { first: fields.get(key)?.first ?? before[1], last: value });
        }
        return [...fields.values()].every(field => field.first === field.last);
    }
    moved(step) { this.cursor += step; }
    /** Pair each history item with the exact inverse for the version just saved. */
    checkpoint(groups) {
        if (groups) {
            let offset = 0;
            for (const step of this.plan(this.cursor)) {
                const inverse = groups.slice(offset, offset + step.edits.length).reverse().flat();
                offset += step.edits.length;
                if (step.forward && step.item && inverse.length)
                    step.item.inverse = this.inputInverse(step.item.textInverse, inverse);
            }
        }
        this.prefix = [];
        this.saved = this.cursor;
    }
    inputInverse(local, server) {
        if (!local || !server.length)
            return server.length ? server : local ? [local] : [];
        const first = server[0];
        // Missing cells and appended text slots need their exact server representation.
        if ("target" in local && "operation" in first) {
            const op = first.operation;
            if (op.kind === "paste" && op.cells?.length === 1 && op.cells[0].value != null)
                return [local, ...server.slice(1)];
        }
        if (textValue(first) && textValue(local))
            return [local, ...server.slice(1)];
        return server;
    }
    clear() {
        this.items = [];
        this.cursor = this.saved = 0;
        this.prefix = [];
    }
}
