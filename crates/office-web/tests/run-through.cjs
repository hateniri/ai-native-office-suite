// The same user actions run in the local regression and in the workstation browser.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {spawn} = require("node:child_process");
const {createInterface} = require("node:readline");
const {once} = require("node:events");

const tools = {
    document:["JK文章", "新しい文章を作る", "週次報告サンプル.jmd"],
    sheet:["JK表計算", "新しい表を作る", "見積書サンプル.jsheet"],
    slides:["JKプレゼン", "新しいスライドを作る", "提案スライドサンプル.jslide"],
    contract:["JK契約書", "新しい契約書を作る", "業務委託契約書サンプル.jmd"],
};
const button = (page, name) => page.getByRole("button", {name, exact:true});
const idle = page => page.locator('#history-tools[aria-busy="false"]').waitFor({state:"attached"});
const clean = page => page.locator("#status", {hasText:"保存済み"}).waitFor();
const dirty = page => page.locator("#status", {hasText:"未保存の変更あり"}).waitFor();
async function click(page, name) { await button(page,name).click(); await idle(page); }
async function travel(page, id) { await page.locator("#"+id).click(); await idle(page); }
async function save(page) {
    const sent = page.waitForResponse(r => r.url().endsWith("/api/document") && r.request().method()==="POST");
    await page.locator("#save").click();
    const reply = await sent;
    assert.equal(reply.status(),200, await reply.text());
    await page.locator("#receipt").waitFor(); await idle(page); await clean(page);
    return reply.request().postDataJSON().edits;
}
async function title(page, value, photograph) {
    await button(page,"題名を変更").click();
    const field = page.getByLabel("文書の題名");
    await field.fill(value);
    if (photograph) await photograph();
    await field.press("Enter");
    await idle(page);
}
async function paragraph(page, text) {
    await click(page,"段落を追加");
    const selected=page.locator(".selected-block");
    await selected.locator("textarea").first().fill(text);
    await selected.locator("textarea").first().press("Enter");
    return selected.getAttribute("data-block-id");
}
async function documentFlow(page, mark, original, bytes) {
    await page.locator("#edit").click();
    const blocks=page.locator(".top-block");
    const ids=()=>blocks.evaluateAll(all=>all.map(el=>el.dataset.blockId));
    const base=await ids();
    const first=await paragraph(page,"初めに共有すること"),second=await paragraph(page,"次回の予定");
    await click(page,"上へ");
    const moved=await ids();
    assert.ok(moved.indexOf(second)<moved.indexOf(first));
    await mark("02a-paragraphs","02-document.png");
    const target=blocks.filter({has:page.locator("label",{hasText:/^見出し /})}).first();
    await target.focus();
    const removed=await target.getAttribute("data-block-id");
    await click(page,"削除");
    assert.ok(!(await ids()).includes(removed));
    await travel(page,"undo"); assert.deepEqual(await ids(),moved);
    await travel(page,"undo"); assert.ok((await ids()).indexOf(first)<(await ids()).indexOf(second));
    while(await page.locator("#undo").isEnabled()) await travel(page,"undo");
    assert.deepEqual(await ids(),base); await clean(page);
    assert.deepEqual(await save(page),[]); assert.deepEqual(await bytes(),original);
    while(await page.locator("#redo").isEnabled()) await travel(page,"redo");
}
async function sheetFlow(page, mark) {
    const cell=(r,c)=>page.locator('.grid tr[data-row="'+r+'"] td[data-column="'+c+'"]');
    const bar=page.locator("#formula-input");
    await cell(1,1).click(); await page.keyboard.type("5"); await page.keyboard.press("Enter"); await idle(page);
    await page.locator(".figures",{hasText:"¥895,702"}).waitFor();
    await cell(0,0).click(); await click(page,"行を追加");
    await cell(1,0).click(); await click(page,"行を上へ");
    assert.equal(await button(page,"行を上へ").isDisabled(),true);
    await mark("02a-table","03-sheet.png");
    await travel(page,"undo"); await travel(page,"redo");
    assert.equal(await cell(0,0).innerText(),"");
    await button(page,"見積書").click();
    await cell(6,1).click(); const oldFormula=await bar.inputValue(); assert.match(oldFormula,/B14/);
    await cell(9,1).click();
    await page.getByLabel("行・列を追加する位置").selectOption("before");
    await click(page,"行を追加");
    await cell(6,1).click(); assert.match(await bar.inputValue(),/B15/);
    await travel(page,"undo"); await cell(6,1).click(); assert.equal(await bar.inputValue(),oldFormula);
    await travel(page,"redo"); await cell(6,1).click(); assert.match(await bar.inputValue(),/B15/);
    await cell(0,4).click();
    await page.locator("#cell-editor").evaluate(el=>{
        const data=new DataTransfer(); data.setData("text/plain","控え\t確認");
        el.dispatchEvent(new ClipboardEvent("paste",{clipboardData:data,bubbles:true,cancelable:true}));
    });
    await idle(page); assert.equal(await cell(0,4).innerText(),"控え"); assert.equal(await cell(0,5).innerText(),"確認");
    await page.getByLabel("列幅 (px)").fill("151"); await click(page,"幅を適用");
    assert.equal(await page.getByLabel("列幅 (px)").inputValue(),"151");
    await travel(page,"undo"); assert.notEqual(await page.getByLabel("列幅 (px)").inputValue(),"151");
    await travel(page,"redo"); assert.equal(await page.getByLabel("列幅 (px)").inputValue(),"151");
}
async function slidesFlow(page, mark) {
    const slides=page.locator(".deck-thumb");
    const count=()=>slides.count();
    const selected=()=>page.locator(".deck-thumb button[aria-current=page] .deck-caption").innerText();
    await page.locator("#edit").click();
    while(await count()>1) { await slides.last().locator("button").click(); await click(page,"スライドを削除"); }
    await save(page); await page.reload(); await clean(page); await page.locator("#edit").click();
    assert.equal(await count(),1);
    for(const name of ["現場からの報告","次回の予定"]){
        await click(page,"スライドを追加");
        const field=page.locator(".deck-page textarea").first();
        await field.fill(name); await field.press("Enter");
    }
    assert.equal(await count(),3);
    await click(page,"スライドを上へ");
    assert.equal(await selected(),"次回の予定");
    assert.equal(await slides.nth(1).locator(".deck-caption").textContent(),"次回の予定");
    await click(page,"スライドを下へ");
    assert.equal(await selected(),"次回の予定");
    assert.equal(await slides.last().locator(".deck-caption").textContent(),"次回の予定");
    await mark("02a-slides","04-slides.png");
    await page.setViewportSize({width:390,height:800});
    await page.locator(".slide-tools").waitFor();
    for(const group of [".slide-tools","#history-tools"]){
        const rect=await page.locator(group).boundingBox();
        assert.ok(rect.x>=0 && rect.x+rect.width<=391,group+" fits phone width");
    }
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=390));
    await mark("02b-phone","05-slides-phone.png");
    await page.setViewportSize({width:1280,height:860});
    await click(page,"スライドを削除");
    assert.equal(await count(),2);assert.equal(await selected(),"現場からの報告");
    await click(page,"スライドを削除"); assert.equal(await count(),1);
    assert.equal(await button(page,"スライドを削除").isDisabled(),true);
    await travel(page,"undo"); assert.equal(await count(),2);
    await travel(page,"redo"); assert.equal(await count(),1);
}
async function sign(page){
    await page.locator("#sign").click();
    await page.getByLabel("甲（委託者） の署名者の氏名").fill("緑川 葉子");
    await page.getByLabel("乙（受託者） の署名者の氏名").fill("青葉 実");
    await button(page,"この順番で署名を始める").click();
    await page.getByLabel("契約書の内容を確認し、合意します").check();
    await button(page,"緑川 葉子 として記名押印する").click();
    await page.locator("#party-0 .seal").waitFor();
}
async function bounded(promise, label) {
    let timer;
    try {
        return await Promise.race([promise,new Promise((_,reject)=>{
            timer=setTimeout(()=>reject(new Error(label+" timed out")),25000);
        })]);
    } finally { clearTimeout(timer); }
}
async function pollMeasurement(page,dir,binary) {
    const other=tools.document[2];
    const child=spawn("python3",["-B","-u",path.join(__dirname,"mcp-poll-save.py"),dir,binary,other],
        {stdio:["pipe","pipe","pipe"]});
    let stderr="";
    child.stderr.on("data",chunk=>{stderr+=chunk;});
    const lines=createInterface({input:child.stdout})[Symbol.asyncIterator]();
    const next=async label=>{
        const line=await bounded(lines.next(),label);
        assert.ok(!line.done,stderr);
        return JSON.parse(line.value);
    };
    const finished=once(child,"exit");
    const pathname="**/api/signing";
    const isPoll=r=>r.url().endsWith("/api/signing") && r.method()==="GET";
    const now=()=>performance.timeOrigin+performance.now();
    let handler;
    try{
        assert.equal((await next("MCP initialization")).ready,true);
        const prior=await page.waitForResponse(r=>isPoll(r.request()),{timeout:25000});
        await prior.finished();
        const previousPoll=prior.request().timing().startTime;
        let start;
        // Take the response from the very request whose dispatch starts the writer.
        // Other requests and the previous tick cannot complete this measurement.
        const poll=new Promise((resolve,reject)=>{
            handler=async route=>{
                const request=route.request();
                if(!isPoll(request) || start!==undefined)return route.continue();
                try{
                    start=now();
                    const sent=route.continue();
                    child.stdin.end("save\n");
                    await sent;
                    const response=await request.response();
                    assert.ok(response,"periodic signing request was cancelled");
                    await response.finished();
                    resolve({status:response.status(),end:now(),body:await response.text()});
                }catch(error){reject(error);}
            };
        });
        await page.route(pathname,handler);
        const response=await bounded(poll,"periodic signing response");
        assert.equal(response.status,200,response.body);
        const measured=await next("concurrent MCP save");
        assert.equal((await bounded(finished,"MCP shutdown"))[0],0,stderr);
        assert.ok(measured.revision_after>measured.revision_before);
        const overlap=Math.min(response.end,measured.end_unix_ms)-Math.max(start,measured.start_unix_ms);
        assert.ok(overlap>0,"periodic request and authenticated save overlapped");
        return {...measured,poll_interval_ms:start-previousPoll,overlap_ms:overlap,
            poll_start_unix_ms:start,poll_response_unix_ms:response.end,poll_status:response.status};
    }finally{
        if(handler)await page.unroute(pathname,handler).catch(()=>{});
        child.stdin.destroy();
        child.kill();
    }
}
async function contractFlow(page, mark, probe) {
    await sign(page); await mark("02a-signing","07-signing.png");
    if(probe)await probe();
    await page.locator("#edit").click();
    const signatureId=await page.evaluate(async()=>{
        const view=await (await fetch("api/document")).json();
        return view.blocks.find(b=>b.type==="table" && b.attrs?.classes?.includes("signature")).id;
    });
    await page.locator('.top-block[data-block-id="'+signatureId+'"]').focus();
    for(const name of ["削除","上へ","下へ"])assert.equal(await button(page,name).isDisabled(),true,name);
    await page.locator(".top-block").first().focus();
    await click(page,"段落を追加");
    await page.locator("#sign").click();
    await page.getByText("本文を変更中です。",{exact:false}).first().waitFor();
    assert.equal(await page.locator("#party-0 .seal").count(),0);
    await mark("02b-dirty-signature","06-contract.png");
    await travel(page,"undo"); await clean(page); await page.locator("#party-0 .seal").waitFor();
    await page.locator("#edit").click();
    await paragraph(page,"追記した契約条件");
    await click(page,"下へ");
}
module.exports={tools,button,idle,clean,dirty,click,save,travel,title,documentFlow,sheetFlow,slidesFlow,contractFlow,pollMeasurement};
