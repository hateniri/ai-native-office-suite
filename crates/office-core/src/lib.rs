//! Shared typed model for JMD, JSheet and JSlide.
mod error;
pub mod model;
mod validation;

pub use error::{Issue, LoadError, SaveError};
pub use model::*;
pub use validation::validate;
