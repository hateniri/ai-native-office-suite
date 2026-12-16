import { element, workspaceFetch } from "./dom.js";
export function setupTemplates(base) {
    const panel = document.querySelector("#templates");
    const list = document.querySelector("#pack-list");
    const file = document.querySelector("#pack-file");
    const status = document.querySelector("#pack-status");
    const api = base + "/api/templates";
    panel.hidden = false;
    async function request(url, options) {
        const response = await workspaceFetch(url, options);
        const result = await response.json();
        if (!response.ok)
            throw new Error(result.error || response.statusText);
        return result;
    }
    function report(error) {
        status.textContent = error instanceof Error ? error.message : String(error);
    }
    async function refresh(message) {
        const { packs } = await request(api);
        list.replaceChildren();
        for (const pack of packs) {
            const section = element("section");
            const name = "status" in pack ? pack.pack_id ?? "識別子不明" : pack.name;
            const description = "status" in pack ? "破損：" + pack.reason
                : [pack.version, pack.publisher, pack.industry, pack.license].join(" · ");
            section.append(element("h3", name), element("p", description));
            list.append(section);
            for (const template of pack.templates) {
                const detail = element("details");
                detail.append(element("summary", template.title), element("code", template.template_id));
                for (const field of template.fields)
                    detail.append(element("p", field.name + (field.required ? "（必須）" : "")));
                if (template.presets.length)
                    detail.append(element("p", "承認手順 " + template.presets.map(p => p.id).join("、")));
                if (template.ai_instructions)
                    detail.append(element("p", template.ai_instructions));
                section.append(detail);
            }
            const id = pack.pack_id;
            if (id === null)
                continue;
            const remove = element("button", "取り外す");
            remove.type = "button";
            remove.setAttribute("aria-label", name + "を取り外す");
            remove.onclick = async () => {
                remove.disabled = true;
                try {
                    await request(api + "/packs/" + encodeURIComponent(id), { method: "DELETE" });
                    await refresh(name + "を取り外しました。");
                }
                catch (error) {
                    report(error);
                    remove.disabled = false;
                }
            };
            section.append(remove);
        }
        status.textContent = message ?? (packs.length ? "" : "登録されたパッケージはありません。");
    }
    panel.ontoggle = () => { if (panel.open)
        refresh().catch(report); };
    file.onchange = async () => {
        const selected = file.files?.[0];
        if (!selected)
            return;
        file.disabled = true;
        try {
            const pack = await request(api + "/packs/" + encodeURIComponent(selected.name), {
                method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: selected
            });
            await refresh(pack.name + "を登録しました。");
        }
        catch (error) {
            report(error);
        }
        finally {
            file.disabled = false;
            file.value = "";
        }
    };
}
