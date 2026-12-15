const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {createHash} = require("node:crypto");
const {execFileSync} = require("node:child_process");
const {test} = require("node:test");
const {tools,button,idle,clean,dirty,save,travel,title,documentFlow,sheetFlow,slidesFlow,contractFlow,pollMeasurement} = require("./run-through.cjs");

const hash = bytes=>createHash("sha256").update(bytes).digest("hex");
const jst = ()=>new Date(Date.now()+9*3600000).toISOString().replace("Z","+09:00");
const row = (page,file) => page.locator(".files li").filter({has:page.locator(".file-detail span",{hasText:file})});
async function guards(page) {
    const errors={pageerror:[],unhandledrejection:[]};
    page.on("pageerror",e=>errors.pageerror.push(e.message));
    await page.exposeFunction("recordOfficeRejection",value=>errors.unhandledrejection.push(value));
    await page.addInitScript(()=>window.addEventListener("unhandledrejection",e=>window.recordOfficeRejection(String(e.reason))));
    return errors;
}
async function visibleState(page,tool){
    if(tool==="sheet")return page.evaluate(()=>[document.querySelector(".figures").textContent,
        [...document.querySelectorAll(".grid td[data-column]")].map(el=>el.textContent),document.querySelector(".sheet-tools input").value]);
    if(tool==="slides")return page.locator(".deck-caption").allTextContents();
    return page.locator(".top-block").evaluateAll(els=>els.map(el=>[el.dataset.blockId,[...el.querySelectorAll("textarea")].map(f=>f.value)]));
}
function selection(page,tool) {
    return page.evaluate(tool=>{
        if(tool==="sheet")return document.querySelector("#cell-address").textContent;
        if(tool==="slides")return document.querySelector(".deck-page").id;
        return document.querySelector(".selected-block")?.dataset.blockId;
    },tool);
}
async function runThrough(s,tool,{mark=async()=>{},measure}={}) {
    const {page,dir,url}=s, [label,create,sample]=tools[tool];
    const stem="確認用_"+label, extension=path.extname(sample),file=stem+extension;
    const fileBytes=()=>fs.readFile(path.join(dir,file));
    const finalTitle="通し確認_"+label+"_111";
    const errors=await guards(page);
    const dialogCount=()=>page.asked.length;
    await page.goto(url); await button(page,create).click(); await page.locator("#create-name").fill(stem);
    await button(page,"作って開く").click(); await clean(page);
    const before=await fileBytes();
    const initialTime=(await fs.stat(path.join(dir,file))).mtimeMs;
    const startDialogs=dialogCount();
    await page.locator("#home").click(); await row(page,file).waitFor();
    assert.equal(dialogCount(),startDialogs);
    await mark("01-create-and-return");
    await row(page,file).locator("a").click(); await clean(page);
    if(tool==="document")await documentFlow(page,mark,before,fileBytes);
    if(tool==="sheet")await sheetFlow(page,mark);
    if(tool==="slides")await slidesFlow(page,mark);
    if(tool==="contract")await contractFlow(page,mark,measure);
    if(tool==="slides")await clean(page); // The added slides were removed again.
    else await dirty(page);
    await mark("02-structure");
    await travel(page,"undo");const afterOne=await visibleState(page,tool);
    await travel(page,"undo");const afterTwo=await visibleState(page,tool);
    assert.notDeepEqual(afterTwo,afterOne,"the second undo restored the previous state");
    await travel(page,"redo");assert.deepEqual(await visibleState(page,tool),afterOne);
    await title(page,"仮題_"+label);assert.equal(await page.locator("#redo").isDisabled(),true);
    await mark("03-undo-redo-branch");
    await title(page,"   ");await page.locator("#error",{hasText:"1〜200文字"}).waitFor();
    assert.equal(await button(page,"題名を変更").textContent(),"仮題_"+label);
    await title(page,finalTitle,()=>mark("04a-edit-title",tool==="document"?"08-title.png":null));
    assert.equal(await page.title(),finalTitle+" ｜ "+label);
    assert.equal(await page.locator("#filename").textContent(),file);
    await mark("04-title");
    const here=page.url();
    const beforeCancel=await visibleState(page,tool),selected=await selection(page,tool);
    page.answer=false;
    let asked=dialogCount();
    await page.locator("#home").click();assert.equal(dialogCount(),asked+1);assert.equal(page.url(),here);
    const back=page.waitForEvent("dialog",d=>d.type()==="beforeunload");
    await page.evaluate(()=>history.back());await back;assert.equal(page.url(),here);
    assert.equal(await page.evaluate(()=>{const e=new Event("beforeunload",{cancelable:true});return !dispatchEvent(e);}),true);
    await page.locator("#file-menu summary").click();await page.locator("#export-pdf").click();assert.equal(dialogCount(),asked+3);
    await page.locator("#file-menu summary").click();await page.locator("#save-as").click();
    await page.locator("#copy-confirm[open]").waitFor();
    await mark("05-unsaved",tool==="document"?"09-unsaved.png":null);
    await button(page,"取り消す").click();
    assert.deepEqual(await visibleState(page,tool),beforeCancel);
    assert.equal(await selection(page,tool),selected);await dirty(page);
    page.answer=true;
    asked=dialogCount();const sent=await save(page);assert.ok(sent.length>0);
    if(tool==="contract")assert.ok(page.asked.slice(asked).some(message=>message.includes("1人分が無効")));
    const saved=await fileBytes();assert.notDeepEqual(saved,before);
    await travel(page,"undo");await dirty(page);assert.notEqual(await button(page,"題名を変更").textContent(),finalTitle);
    await travel(page,"redo");await clean(page);assert.equal(await button(page,"題名を変更").textContent(),finalTitle);
    await save(page);assert.deepEqual(await fileBytes(),saved);
    assert.equal(await page.evaluate(()=>{const e=new Event("beforeunload",{cancelable:true});return !dispatchEvent(e);}),false);
    const savedView=await page.evaluate(async()=>await (await fetch("api/document")).json());
    await mark("06-save-undo-redo");
    asked=dialogCount();await page.locator("#home").click();await row(page,file).waitFor();
    assert.equal(dialogCount(),asked);
    assert.equal(await row(page,file).locator(".file-title").innerText(),finalTitle);
    const modified=Date.parse(await row(page,file).locator("time").getAttribute("datetime"));
    assert.ok(modified>Math.floor(initialTime),"updated file time");
    const opened=page.waitForResponse(r=>r.url().endsWith("/api/document") && r.request().method()==="GET");
    await row(page,file).locator("a").click();await clean(page);
    assert.deepEqual(await (await opened).json(),savedView);
    assert.equal(await button(page,"題名を変更").textContent(),finalTitle);
    assert.equal(await page.locator("#undo").isDisabled(),true);assert.deepEqual(await fileBytes(),saved);
    await mark("07-reopen");
    await page.locator("#home").click();await row(page,file).waitFor();
    await row(page,file).getByRole("button",{name:"名前の変更"}).click();
    const rename=page.locator("#rename input"), commit=button(page,"変更する");
    page.expectErrors=true;
    await rename.fill(path.basename(sample,extension));
    const reply=page.waitForResponse(r=>r.request().method()==="PATCH");await commit.click();
    assert.equal((await reply).status(),409);await page.locator("#rename .dialog-error").waitFor();
    page.expectErrors=false;
    const renamedStem="整理済_"+label,renamed=renamedStem+extension;
    await rename.fill(renamedStem);await commit.click();await row(page,renamed).waitFor();
    await row(page,renamed).getByRole("button",{name:"削除",exact:true}).click();
    const trashed=page.locator("#trash-files li",{hasText:renamed});await trashed.waitFor();
    if(tool==="document"){await trashed.scrollIntoViewIfNeeded();await mark("08a-trash","01-entrance.png");}
    await trashed.getByRole("button",{name:"元に戻す"}).click();await row(page,renamed).locator("a").click();await clean(page);
    assert.equal(await button(page,"題名を変更").textContent(),finalTitle);
    assert.equal(await page.locator("#filename").textContent(),renamed);
    assert.deepEqual(await fs.readFile(path.join(dir,renamed)),saved);
    await mark("08-rename-delete-restore");
    assert.deepEqual(errors,{pageerror:[],unhandledrejection:[]});
    return {tool:label,errors,original_sha256:hash(before),saved_sha256:hash(saved),restored_sha256:hash(await fs.readFile(path.join(dir,renamed)))};
}
function register(open) {
    for(const tool of Object.keys(tools)){
        test("common editing from creation to trash restoration: "+tools[tool][0],{timeout:150000},async t=>{
            const s=await open(t,undefined,true);
            const start=jst(),started=performance.now(),images=[],root=process.env.OFFICE111_RUN_DIR;
            let last=started;
            const dest=root && path.join(root,tool);
            if(dest)await fs.mkdir(dest,{recursive:true});
            let measure;
            const mark=async(key)=>{
                if(!dest)return;
                const file=key+".png";
                const bytes=await s.page.screenshot({path:path.join(dest,file),animations:"disabled"});
                const now=performance.now();
                images.push({file,taken_jst:jst(),elapsed_ms:Math.round(now-started),step_ms:Math.round(now-last),
                    sha256:hash(bytes),viewport:s.page.viewportSize()});
                last=now;
            };
            const result=await runThrough(s,tool,{mark,measure:tool==="contract"?async()=>{
                measure=await pollMeasurement(s.page,s.dir,process.env.OFFICE_MCP_BIN || "office-mcp");
            }:undefined});
            if(dest)await fs.writeFile(path.join(dest,"result.json"),JSON.stringify({...result,
                commit:execFileSync("git",["rev-parse","HEAD"],{encoding:"utf8"}).trim(),started_jst:start,ended_jst:jst(),images,measure},null,2)+"\n");
        });
    }
}
function historyChecks(open) {
    test("focus sessions, native input undo and IME keep the application's edit boundaries", async t=>{
        const s=await open(t); const {page}=s;
        await s.enter("document");await page.locator("#edit").click();
        const area=page.locator("#blocks textarea").first();
        const original=await area.inputValue();
        await area.focus();await area.press("End");await page.keyboard.type("3");
        await area.press("Control+z");
        assert.equal(await area.inputValue(),original);
        assert.equal(await page.locator("#redo").isDisabled(),true);
        await area.dispatchEvent("compositionstart");
        await area.fill("変換中");await area.dispatchEvent("keydown",{key:"Enter",isComposing:true});
        await page.locator("#undo").evaluate(b=>b.click());
        assert.equal(await area.inputValue(),"変換中");
        assert.equal(await page.locator("#redo").isDisabled(),true);
        await area.dispatchEvent("compositionend");
        await area.fill("確定した文章");await area.press("Enter");
        await title(page,"別の題名");
        await travel(page,"undo");
        const edits=await save(page);
        assert.equal(edits.length,1);assert.equal(edits[0].text,"確定した文章");
        await travel(page,"undo");await dirty(page);
        assert.equal(await area.inputValue(),original);
        const inverse=await save(page);assert.equal(inverse[0].text,original);
        const redo=page.locator("#redo");
        assert.equal(await redo.isEnabled(),true);
        await page.reload();await clean(page);
        assert.equal(await redo.isDisabled(),true);
        assert.equal(await page.locator("#undo").isDisabled(),true);
    });
    test("one hundred undo items retain the older uncommitted title edits", {timeout:90000}, async t=>{
        const s=await open(t);const {page}=s;await s.enter("document");
        // Use real DOM entry, input and Enter events for every title session.
        await page.evaluate(()=>{
            for(let i=1;i<=102;i++){
                document.querySelector("#title button").click();
                const field=document.querySelector("#title input");
                field.value="履歴"+i;field.dispatchEvent(new Event("input",{bubbles:true}));
                field.dispatchEvent(new KeyboardEvent("keydown",{key:"Enter",bubbles:true}));
            }
        });
        assert.equal(await button(page,"題名を変更").textContent(),"履歴102");
        for(let i=0;i<100;i++){await page.locator("#undo").evaluate(b=>b.click());await idle(page);}
        assert.equal(await page.locator("#undo").isDisabled(),true);await dirty(page);
        assert.equal(await button(page,"題名を変更").textContent(),"履歴2");
        const pending=await save(page);
        assert.deepEqual(pending.map(op=>op.title),["履歴1","履歴2"]);
    });
    test("grid selection uses application undo shortcuts and clean departures need no confirmation", async t=>{
        const s=await open(t);const {page}=s;await s.enter("sheet");
        const cell=page.locator('.grid tr[data-row="1"] td[data-column="1"]');
        const old=await cell.innerText();
        await button(page,"自動幅").click();await idle(page);
        assert.equal(await page.locator("#undo").isDisabled(),true);
        await cell.click();await page.keyboard.type("5");await page.keyboard.press("Enter");await idle(page);
        await cell.click();await page.keyboard.press("Control+z");await idle(page);await clean(page);
        assert.equal(await cell.innerText(),old);
        await page.keyboard.press("Control+y");await idle(page);await dirty(page);
        assert.equal(await cell.innerText(),"5");
        await page.keyboard.press("Meta+z");await idle(page);await clean(page);
        await page.keyboard.press("Meta+Shift+z");await idle(page);await dirty(page);
        await save(page);
        const asked=page.asked.length;
        await page.locator("#file-menu summary").click();await page.locator("#save-as").click();
        await page.locator("#copy[open]").waitFor();assert.equal(await page.locator("#copy-confirm").isVisible(),false);
        await page.keyboard.press("Escape");
        await page.locator("#file-menu summary").click();
        const download=page.waitForEvent("download");
        await page.locator("#export-pdf").click();await download;
        await page.evaluate(()=>history.back());await page.locator("#tools").waitFor();
        assert.equal(page.asked.length,asked);
    });
}
module.exports={register:open=>{register(open);historyChecks(open);},runThrough,guards};
