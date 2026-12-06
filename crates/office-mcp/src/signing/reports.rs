use super::{Result, db_error, model::Envelope, new_id, sha, store};
use base64::{Engine, engine::general_purpose::STANDARD};
use office_core::{Block, BlockKind, Document, Inline, KnownBlock};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

pub fn encoded(mime: &str, bytes: &[u8]) -> Value {
    json!({"mime_type":mime,"encoding":"base64","bytes":bytes.len(),"hash":sha(bytes),"data":STANDARD.encode(bytes)})
}
pub fn seal(db: &Connection, ws: &crate::workspace::Workspace, e: &Envelope) -> Result<()> {
    let events = store::history(db, e.signing_id)?;
    let report = json!({"format":"office-signing-evidence-v1","envelope":e,"events":events,
        "verification":{"tool":"signing_verify","basis":"L1_evidence_chain","cryptographic_signature":false,"timestamp":false}});
    let machine = serde_json::to_vec_pretty(&report).map_err(db_error)?;
    let report_id = new_id()?;
    let header = serde_json::from_value(
        json!({"format":"jmd","format_version":office_core::CURRENT_VERSION,"id":report_id,
        "title":"L1 簡易サインの証跡レポート","language":"ja-JP","writing_mode":"horizontal",
        "created_at":e.created_at,"updated_at":e.updated_at,"created_by":"service:workflow"}),
    )
    .map_err(db_error)?;
    let mut doc = office_core::DocFile {
        header,
        blocks: Vec::new(),
        warnings: Vec::new(),
        package: None,
    };
    let mut lines=vec![format!("対象文書　{}",e.target.source_name),format!("依頼者　{}",e.created_by),
        format!("確定 PDF　{}",e.target.finalized_id),format!("最終ハッシュ　{}",e.target.document_hash),
        format!("署名依頼　{}",e.signing_id),format!("証跡の末尾　{}",e.evidence.chain_hash),
        "L1 は証跡による合意です。対象 PDF のバイトは同一で、証明書とタイムスタンプは使用しません。".into()];
    for s in &e.signers {
        lines.push(format!(
            "{}（{}）　{}　{}　{}　署名 ID {}",
            s.name,
            s.actor,
            s.level,
            s.auth_method.as_deref().unwrap_or_default(),
            s.signed_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
            s.signature_id.map(|id| id.to_string()).unwrap_or_default()
        ));
    }
    for event in &events {
        lines.push(format!(
            "{}　{}　{}　{}",
            event["seq"],
            event["at"].as_str().unwrap_or_default(),
            event["actor"].as_str().unwrap_or_default(),
            event["type"].as_str().unwrap_or_default()
        ));
    }
    lines.push("検証には signing_verify に署名依頼 ID を指定してください。".into());
    for line in lines {
        let mut block = KnownBlock::new(new_id()?, BlockKind::Paragraph);
        block.content.push(Inline::text(line));
        doc.blocks.push(Block::Known(block));
    }
    let hash = sha(&machine);
    let (pdf, _) = ws
        .render_archive(
            &Document::Doc(doc),
            &office_pdf::ArchiveSource {
                revision: 1,
                content_hash: &hash,
                finalized_id: report_id,
                finalized_at: &e.updated_at.to_rfc3339(),
            },
        )
        .map_err(|err| {
            crate::server::failure(
                "pdf_generation_failed",
                err,
                json!({"artifact":"evidence_report"}),
            )
        })?;
    db.execute("INSERT INTO signing_seals(signing_id,finalized_id,final_hash,chain_hash,event_count,json_report,pdf_report,json_hash,pdf_hash)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![e.signing_id.to_string(),e.target.finalized_id.to_string(),e.target.document_hash,
            e.evidence.chain_hash,e.evidence.count,machine,pdf,hash,sha(&pdf)]).map_err(db_error)?;
    super::source::current(ws, &e.target)?;
    if e.expires_at.is_some_and(|t| t <= super::now()) {
        return Err(super::invalid(
            "/expires_at",
            "完了処理中に署名期限を過ぎました。",
        ));
    }
    super::source::anchor(db, ws, e, &hash, &sha(&pdf))
}
pub fn read(db: &Connection, e: &Envelope) -> Result<Option<Value>> {
    let row = db
        .query_row(
            "SELECT json_report,pdf_report FROM signing_seals WHERE signing_id=?1",
            [e.signing_id.to_string()],
            |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?)),
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.map(|(machine,pdf)|json!({"json":encoded("application/json",&machine),"pdf":encoded("application/pdf",&pdf)})))
}
