//! Deterministic field definitions. Sheet indices are zero-based, cell ranges are
//! inclusive A1 areas. Neither the schema nor its evidence carries entered values.
mod amount;
mod detail;
mod extract;
mod grid;
mod labels;
mod template;

pub use template::{Template, xlsx_to_template};

use crate::{Error, Result, ir};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Invoice,
    Estimate,
    PurchaseOrder,
    DailyReport,
    Inspection,
    Application,
    Notification,
    Declaration,
    Calculation,
    Survey,
    Overview,
    Unknown,
}

impl Form {
    fn transaction(self) -> bool {
        matches!(self, Self::Invoice | Self::Estimate | Self::PurchaseOrder)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Invoice => "請求書",
            Self::Estimate => "見積書",
            Self::PurchaseOrder => "発注書",
            Self::DailyReport => "作業日報",
            Self::Inspection => "点検表",
            Self::Application => "申請書",
            Self::Notification => "届出書",
            Self::Declaration => "申告書",
            Self::Calculation => "計算書",
            Self::Survey => "調査票",
            Self::Overview => "概況書",
            Self::Unknown => "様式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Title,
    IssueDate,
    ValidUntil,
    CounterpartyName,
    CounterpartyAddress,
    IssuerName,
    IssuerAddress,
    IssuerRegistration,
    ApplicantName,
    ApplicantAddress,
    LineItems,
    Subtotal,
    Tax,
    Total,
    DocumentNumber,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    TitleText,
    CenteredTitle,
    AdjacentLabel,
    InlineLabel,
    AddresseeSuffix,
    AlignedCompanyName,
    DateFormat,
    SummaryFormula,
    TaxBand,
    HeaderAndRows,
    DigitBoxes,
    CalendarBoxes,
    CurrencyAboveTaxBreakdown,
    CodedApplicantField,
}

impl Rule {
    /// Fixed rule strength, on a 0–100 scale.
    pub fn confidence(self) -> u8 {
        match self {
            Self::TitleText | Self::HeaderAndRows => 100,
            Self::DigitBoxes | Self::CalendarBoxes | Self::SummaryFormula | Self::TaxBand => 98,
            Self::AdjacentLabel
            | Self::InlineLabel
            | Self::CenteredTitle
            | Self::CodedApplicantField
            | Self::CurrencyAboveTaxBreakdown => 95,
            Self::AddresseeSuffix => 90,
            Self::DateFormat => 75,
            Self::AlignedCompanyName => 70,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Evidence {
    pub rule: Rule,
    /// Range of the label, header or other cell on which the rule acted.
    pub source: String,
}

#[derive(Debug, Serialize)]
pub struct ColumnMapping {
    pub role: &'static str,
    pub header: String,
    pub data: String,
}

#[derive(Debug, Serialize)]
pub struct Detail {
    pub header: String,
    pub data: String,
    pub columns: Vec<ColumnMapping>,
}

#[derive(Debug, Serialize)]
pub struct Part {
    pub role: &'static str,
    pub range: String,
}

#[derive(Debug, Serialize)]
pub struct Field {
    pub id: String,
    pub kind: FieldKind,
    pub range: String,
    pub evidence: Evidence,
    pub confidence: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_rate_percent: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Detail>,
    /// Ordered writable cells for entries split across boxes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Binding {
    Mapped { field_id: String },
    MissingCandidate,
    NotApplicable,
}

#[derive(Debug, Serialize)]
pub struct SearchMetadata {
    pub transaction_date: Binding,
    pub transaction_amount: Binding,
    pub counterparty: Binding,
}

#[derive(Debug, Serialize)]
pub struct SheetSchema {
    pub sheet_index: usize,
    pub form: Form,
    pub fields: Vec<Field>,
    pub search_metadata: SearchMetadata,
}

#[derive(Debug, Serialize)]
pub struct Schema {
    pub schema_version: u32,
    pub sheets: Vec<SheetSchema>,
}

impl Schema {
    /// Exact sidecar bytes covered by meta.source.schema_sha256.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec_pretty(self).map_err(|e| Error::new(e.to_string()))?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    pub fn sha256(&self) -> Result<String> {
        Ok(format!("{:x}", Sha256::digest(self.to_bytes()?)))
    }

    pub fn proposals(
        &self,
        book: &ir::Workbook,
        provider: &impl ProposalProvider,
    ) -> Result<ProposalSet> {
        Ok(ProposalSet {
            schema_sha256: self.sha256()?,
            changes: provider.propose(book, self),
        })
    }
}

pub fn extract_schema(book: &ir::Workbook) -> Result<Schema> {
    let sheets = book
        .sheets
        .iter()
        .enumerate()
        .map(|(index, sheet)| Ok(extract::analyze(sheet, index)?.schema))
        .collect::<Result<_>>()?;
    Ok(Schema {
        schema_version: 1,
        sheets,
    })
}

/// Diffs are returned separately. They do not participate in the baseline bytes,
/// search bindings, template blanking or provenance hash.
#[derive(Debug, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Proposal {
    Add {
        sheet_index: usize,
        kind: FieldKind,
        range: String,
    },
    Replace {
        field_id: String,
        kind: FieldKind,
        range: String,
    },
}

pub trait ProposalProvider {
    fn propose(&self, source: &ir::Workbook, baseline: &Schema) -> Vec<Proposal>;
}

#[derive(Debug, Serialize)]
pub struct ProposalSet {
    pub schema_sha256: String,
    pub changes: Vec<Proposal>,
}
