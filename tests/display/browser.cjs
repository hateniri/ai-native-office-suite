"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const {createHash} = require("node:crypto");
const {chromium, webkit} = require("playwright-core");
const [engine, url, output] = process.argv.slice(2);
const files = {document:"report.jmd", sheet:"estimate.jsheet", slides:"proposal.jslide", contract:"contract.jmd"};
const sha = bytes => createHash("sha256").update(bytes).digest("hex");
const warnings = "書き出す PDF には、この画面の記名押印（模擬）は入りません。記名押印欄は、印の場所を示した空欄で出力されます。書き出しますか？";
const numberList = ns => ns.slice(0,5).map(n=>n+"枚目").concat(ns.length>5?["ほか"+(ns.length-5)+"枚"]:[]).join("、");

async function open(page, name) {
    await page.goto(url + "/files/" + name + "/");
    await page.locator('html[data-body-fonts="ready"] #document[aria-busy="false"]').waitFor();
    await page.evaluate(async () => {await document.fonts.ready; await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));});
}

function measure(tool) {
    const issue = [];
    const rect = e => e.getBoundingClientRect();
    const show = e => e && e.checkVisibility ? e.checkVisibility() && rect(e).width > 0 : e && rect(e).width > 0;
    const at = s => document.querySelector(s);
    const visible = s => [...document.querySelectorAll(s)].filter(show);
    function row(elements, label, bounds) {
        if (!elements.length) {issue.push(label + "が空"); return;}
        const first = rect(elements[0]);
        for (let i=0; i<elements.length; i++) {
            const b = rect(elements[i]);
            if (b.x < bounds.left-1 || b.right > bounds.right+1 || b.bottom < first.top+1 || b.top > first.bottom-1)
                issue.push(label+"の段落ち・見切れ "+elements[i].textContent);
            for (const previous of elements.slice(0,i)) {
                const a = rect(previous);
                if (Math.min(a.right,b.right)-Math.max(a.left,b.left)>1 && Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top)>1)
                    issue.push(label+"の重なり "+elements[i].textContent);
            }
        }
    }
    const bar = at(".toolbar");
    const buttons = visible(".toolbar summary, .toolbar .actions button, .toolbar #home").filter(e=>!e.closest("details:not([open]) > div"));
    row(buttons,"道具の帯", {left:0,right:innerWidth});
    for (const e of buttons) {
        const b = rect(e), hit = document.elementFromPoint(b.x+b.width/2,b.y+b.height/2);
        if (!e.disabled && hit && !e.contains(hit)) issue.push(e.textContent+"の中央が押せない");
    }
    const regions = {document:"#blocks",sheet:".grid-scroll",slides:".deck-surface > .deck-canvas",contract:"#blocks"};
    const content = at(regions[tool]);
    const bodies = {document:"#blocks p, #blocks .body-heading",sheet:".grid td",slides:".deck-surface .deck-title, .deck-surface .deck-content p",contract:"#blocks .party .signer span:first-child, #blocks .party .seal, #blocks p"};
    const nodes = visible(bodies[tool]).filter(e => e.textContent.trim() && !e.closest(".section-meta,.notice,.block-tools"));
    const fonts = {};
    for (const e of nodes) {
        const style = getComputedStyle(e);
        const family = style.fontFamily.split(",")[0].replace(/['"]/g,"").trim();
        if (!["Office Gothic","Office Mincho"].includes(family)) {issue.push("本文の字体 "+family+": "+e.textContent.slice(0,16));continue;}
        const name = (family==="Office Gothic"?"NotoSans":"NotoSerif")+"CJKjp-"+(Number(style.fontWeight)>=600?"Bold":"Regular")+".otf";
        fonts[name] = [...new Set((fonts[name]||"")+e.textContent.replace(/\s/g,""))].join("");
        if (e.clientWidth && e.scrollWidth>e.clientWidth+1) issue.push("本文の横見切れ "+e.textContent.slice(0,15));
    }
    if (!nodes.length) issue.push("本文の描画が空");
    function lines(e) {
        const range = document.createRange();range.selectNodeContents(e);
        return new Set([...range.getClientRects()].filter(r=>r.width).map(r=>Math.round(r.top))).size;
    }
    for (const e of visible("#metadata time, .cell-address, .grid td").filter(e=>e.matches("time,.cell-address")||/[0-9],[0-9]{3}/.test(e.textContent))) {
        if (lines(e)!==1) issue.push("途中で改行 "+e.textContent);
    }
    const tokenRoot = tool === "slides" ? content : at("#document");
    const walker = document.createTreeWalker(tokenRoot, NodeFilter.SHOW_TEXT);
    const tokens = [];
    for (let text = walker.nextNode(); text; text = walker.nextNode()) {
        if (!show(text.parentElement)) continue;
        const pattern = /(?:\d{4}年)?\d{1,2}月\d{1,2}日|\d{4}-\d{2}-\d{2}|[¥￥][\d,]+|\d[\d,]*円/g;
        for (const match of text.data.matchAll(pattern)) {
            const range = document.createRange();
            range.setStart(text, match.index);
            range.setEnd(text, match.index + match[0].length);
            const rows = new Set([...range.getClientRects()].filter(r => r.width).map(r => Math.round(r.top)));
            if (rows.size > 1) issue.push("金額・日付の途中で改行 " + match[0]);
            if (rows.size) tokens.push(match[0]);
        }
    }
    const groups = tool==="sheet"?[".sheet-tools",".sheet-tabs"]:tool==="slides"?[".deck-nav"]:[];
    for (const sel of groups) {
        if (!at(sel)) continue;
        const controls = visible(sel+" button, "+sel+" select, "+sel+" input");
        if (controls.length) row(controls,sel,rect(at(sel)));
    }
    if (document.documentElement.scrollWidth>innerWidth+1) issue.push("画面の横はみ出し");
    const faces = [...document.fonts].map(f=>[f.family.replace(/['"]/g,""),f.weight,f.status]);
    if (faces.filter(f=>f[2]==="loaded" && /^Office /.test(f[0])).length!==4) issue.push("4字体の読み込み "+JSON.stringify(faces));
    return {tool, width:innerWidth,height:innerHeight, body_width:rect(content).width, toolbar_height:rect(bar).height,
        issue, fonts, faces, tokens, font_selector:bodies[tool], buttons:buttons.map(e=>e.textContent)};
}

async function physicalFaces(page, selector) {
    if (engine === "webkit") {
        return await page.locator(selector).first().evaluate(e=>{
            const ctx=document.createElement("canvas").getContext("2d"), s=getComputedStyle(e);
            const family=s.fontFamily.split(",")[0], sample="横浜 第一工場 ABCij-125";
            ctx.font=s.fontWeight+" 42px "+family;const actual=ctx.measureText(sample).width;
            ctx.font=s.fontWeight+" 42px monospace";
            return {family,loaded:document.fonts.check(s.fontWeight+" 42px "+family,sample), distinguishable:Math.abs(actual-ctx.measureText(sample).width)>0.1};
        });
    }
    const cdp=await page.context().newCDPSession(page);
    try {
        await cdp.send("DOM.enable");await cdp.send("CSS.enable");
        const {root}=await cdp.send("DOM.getDocument");const {nodeIds}=await cdp.send("DOM.querySelectorAll",{nodeId:root.nodeId,selector});
        const fonts=[];
        for(const nodeId of nodeIds.slice(0,30)) {
            const result=await cdp.send("CSS.getPlatformFontsForNode",{nodeId});
            fonts.push(...result.fonts.filter(f=>f.glyphCount>0));
        }
        assert.ok(fonts.length,selector);
        assert.ok(fonts.every(f=>f.isCustomFont && /^Noto(Sans|Serif)CJKjp/.test(f.postScriptName)),JSON.stringify(fonts));
        return {postscript:[...new Set(fonts.map(f=>f.postScriptName))]};
    } finally {await cdp.detach();}
}

async function board(page, view, i, player=false) {
    const selector = player?".deck-player .deck-canvas":".deck-surface > .deck-canvas";
    const boxes = await page.locator(selector).evaluate(frame=>{
        const b = frame.getBoundingClientRect();
        return {w:b.width,h:b.height,slots:[...frame.querySelectorAll(".deck-box")].map(e=>{
            const r=e.getBoundingClientRect();return {role:e.dataset.role,x:r.x-b.x,y:r.y-b.y,w:r.width,h:r.height};
        })};
    });
    assert.ok(Math.abs(boxes.w-boxes.h*16/9)<=1,JSON.stringify(boxes));
    const places=view.layouts.find(l=>l.name===view.slides[i].layout).placeholders;
    assert.equal(boxes.slots.length,places.length);
    places.forEach(({role,box},n)=>{
        assert.equal(boxes.slots[n].role,role);
        for(const key of ["x","y","w","h"]) {
            const expected=box[key]*(key==="x"||key==="w"?boxes.w/1920:boxes.h/1080);
            assert.ok(Math.abs(boxes.slots[n][key]-expected)<=1,role+" "+key);
        }
    });
    return boxes;
}

async function exporting(page, accept) {
    let asked=[], count=0;
    const dialogs=async d=>{asked.push(d.message());if(accept) await d.accept(); else await d.dismiss();};
    const requests=r=>{if(new URL(r.url()).pathname.endsWith("/api/pdf")) count++;};
    page.on("dialog",dialogs);page.on("request",requests);
    try {
        await page.locator("#file-menu summary").click();
        const downloaded=accept?page.waitForEvent("download"):undefined;
        await page.locator("#export-pdf").click();
        if (downloaded) {const item=await downloaded; assert.equal(await item.failure(),null);}
        await page.waitForFunction(()=> !document.querySelector("#status").textContent.includes("作成中"));
        return {asked,count};
    } finally {page.off("dialog",dialogs);page.off("request",requests);}
}

async function main() {
    const browser=engine==="webkit"?await webkit.launch():await chromium.launch(engine==="edge"?{channel:"msedge"}:process.env.CHROME_BIN?{executablePath:process.env.CHROME_BIN}:{});
    const report={engine,version:browser.version(),platform:process.platform,views:[],glyphs:{},slides:[],warnings:{}};
    try {
        const context=await browser.newContext({locale:"ja-JP",timezoneId:"Asia/Tokyo",deviceScaleFactor:process.platform==="darwin"?2:1,viewport:{width:1280,height:640}});
        const page=await context.newPage();
        const errors=[];page.on("pageerror",err=>errors.push(String(err)));
        page.setDefaultTimeout(15000);
        const sizes=[[1280,640],[1536,784]];
        if(process.platform==="darwin") sizes.push([1440,900]);
        for(const [width,height] of sizes) {
            await page.setViewportSize({width,height});
            for(const [tool,name] of Object.entries(files)) {
                await open(page,name);
                const metrics=await page.evaluate(measure,tool);
                assert.deepEqual(metrics.issue,[],tool+" "+width+" "+JSON.stringify(metrics.issue));
                metrics.actual=await physicalFaces(page,metrics.font_selector);
                if(engine==="webkit") assert.ok(metrics.actual.loaded && metrics.actual.distinguishable,JSON.stringify(metrics.actual));
                for(const [font,chars] of Object.entries(metrics.fonts)) report.glyphs[font]=[...new Set((report.glyphs[font]||"")+chars)].join("");
                report.views.push(metrics);
                if(tool!=="slides") continue;
                const data=await (await page.request.get(url+"/files/"+name+"/api/document")).json();
                for(let i=0;i<data.slides.length;i++) {
                    await page.locator(".deck-thumb button").nth(i).click();
                    report.slides.push({width,i,boxes:await board(page,data,i)});
                    assert.equal(await page.locator(".deck-warning").isVisible(),false,"通常のスライド "+(i+1));
                }
                await page.locator(".deck-thumb button").first().click();await page.locator(".deck-play").click();
                const player=page.locator(".deck-player[open]");await player.waitFor();
                assert.doesNotMatch(await player.innerText(),/JK-SECRET|発表者ノート/);
                for (const [action,expected] of [["ArrowRight",1],["Space",2],["click",3],["ArrowRight",3],["ArrowLeft",2]]) {
                    if(action==="click") await player.locator(".deck-canvas").click(); else await page.keyboard.press(action);
                    await player.locator('[data-play-index="'+expected+'"]').waitFor();await board(page,data,expected,true);
                }
                await page.keyboard.press("Escape");await player.waitFor({state:"hidden"});
            }
        }
        for(const [name,n,unplaced] of [["overflow-1",1,false],["overflow-2",2,false],["overflow-7-unplaced",7,true],["overflow-1-unplaced",1,true]]) {
            await open(page,name+".jslide");
            const over=n!==1||!unplaced;
            for(let i=0;i<n;i++) {
                await page.locator(".deck-thumb button").nth(i).click();
                await page.waitForFunction(expected=>!document.querySelector(".deck-warning").hidden===expected,over);
            }
            const ids=Array.from({length:n},(_,i)=>i+1), labels=numberList(ids), lines=[];
            if(over) lines.push(labels+"のスライドは、文字が枠に収まっていません。PDF には枠に収まる行までを出力し、残りの行は出力しません。");
            if(unplaced) lines.push(labels+"のスライドには、配置に欄の無い内容があり、PDF に出力しません。");
            const result=await exporting(page,false);
            assert.deepEqual(result,{asked:[lines.join("\n")+"書き出しますか？"],count:0});
            report.warnings[name]=result;
        }
        await open(page,"contract.jmd");
        const base=url+"/files/contract.jmd/api/";
        const api=async (route, data)=>{const response=data?await page.request.post(base+route,{data,headers:{Origin:url}}):await page.request.get(base+route);assert.ok(response.ok(),await response.text().then(s=>s.slice(0,140)));return response;};
        assert.deepEqual(await exporting(page,true),{asked:[],count:1});
        const blank=await (await api("pdf")).body();
        const record=await (await api("signing")).json();
        await api("signing",{action:"start",content_hash:record.content_hash,signers:record.parties.map((party,i)=>({party:i,name:party.name}))});
        await api("signing",{action:"sign",content_hash:record.content_hash,position:0});
        await open(page,"contract.jmd");await page.locator(".party .seal").waitFor();
        assert.equal(await page.locator(".party .seal").count(),1);
        assert.equal(await page.locator(".party .seal-place").count(),1);
        const date=await page.locator(".party .signed-at").first().innerText();assert.match(date,/記名押印/);
        const seal=await physicalFaces(page,".party .seal");if(engine==="webkit") assert.ok(seal.loaded&&seal.distinguishable);
        assert.deepEqual(await exporting(page,false),{asked:[warnings],count:0});
        assert.deepEqual(await exporting(page,true),{asked:[warnings],count:1});
        assert.deepEqual(await (await api("pdf")).body(),blank);
        report.contract_sha256=sha(blank);
        // A later body revision invalidates the old seal without changing the saved record.
        await open(page,"contract-stale.jmd");
        const staleApi=url+"/files/contract-stale.jmd/api/";
        const post=async(route,data)=>{const r=await page.request.post(staleApi+route,{data,headers:{Origin:url}});assert.ok(r.ok(),await r.text());return r.json();};
        const initial=await (await page.request.get(staleApi+"signing")).json();
        await post("signing",{action:"start",content_hash:initial.content_hash,signers:initial.parties.map((p,i)=>({party:i,name:p.name}))});
        await post("signing",{action:"sign",content_hash:initial.content_hash,position:0});
        const view=await (await page.request.get(staleApi+"document")).json();
        const paragraph=view.blocks.find(b=>b.type==="paragraph" && b.content[0].t==="text");
        await post("document",{base_revision:view.revision,edits:[{block_id:paragraph.id,inline_path:[0],part:"text",text:"改定後の契約条件を確認する。"}]});
        const stale=await (await page.request.get(staleApi+"signing")).json();assert.ok(stale.stale);
        await open(page,"contract-stale.jmd");assert.deepEqual(await exporting(page,true),{asked:[],count:1});
        report.stale_sha256=sha(await (await page.request.get(staleApi+"pdf")).body());
        await page.setViewportSize({width:390,height:800});await open(page,"estimate.jsheet");
        const mobile=await page.evaluate(()=>{
            const areas=Object.fromEntries([".sheet-tabs",".cell-note",".figures",".document-header"].map(s=>[s,document.querySelector(s).getBoundingClientRect().toJSON()]));
            const overlaps=(a,b)=>Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top)>1 && Math.min(a.right,b.right)-Math.max(a.left,b.left)>1;
            return {areas,tabsCoverTitle:overlaps(areas[".sheet-tabs"],areas[".document-header"]),totalsCoverHint:overlaps(areas[".figures"],areas[".cell-note"])};
        });
        assert.ok(!mobile.tabsCoverTitle && !mobile.totalsCoverHint);report.mobile=mobile;
        // A fresh load must keep the body hidden until every original has arrived.
        const delayed=await browser.newContext();
        try {
            const probe=await delayed.newPage();let release, reached;
            const stalled=new Promise(r=>{release=r;}), pending=new Promise(r=>{reached=r;});
            await probe.route("**/fonts/NotoSerifCJKjp-Bold.otf",async route=>{reached();await stalled;await route.abort();});
            await probe.goto(url+"/files/report.jmd/",{waitUntil:"domcontentloaded"});await pending;
            assert.equal(await probe.locator("#document").evaluate(e=>getComputedStyle(e).visibility),"hidden");
            release();await probe.locator("#error").filter({hasText:"同梱の本文フォントを読み込めません"}).waitFor();
            assert.equal(await probe.locator("#blocks").innerText(),"");
        } finally {await delayed.close();}
        assert.deepEqual(errors,[]);
        fs.writeFileSync(output,JSON.stringify(report,null,2));
    } finally {await browser.close();}
}
main().catch(e=>{console.error(e);process.exitCode=1;});
