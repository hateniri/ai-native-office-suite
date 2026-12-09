mod invoice;
mod template;
pub use invoice::{FormIssue, InvoiceReport, TaxGroup, validate_form};
pub(crate) use template::{BLANK_PARAGRAPH, map_template_fields, template_fields};
pub use template::{Generated, generate_from_template};
