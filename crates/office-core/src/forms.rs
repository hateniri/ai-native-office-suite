mod invoice;
mod template;
pub use invoice::{FormIssue, InvoiceReport, TaxGroup, validate_form};
pub use template::{Generated, generate_from_template};
