pub mod domain;
pub mod handler;

pub use domain::{BuilderError, ElaborationError, ErrorCategory, KernelError, StateError};
pub use handler::{
    BuilderError as PyBuilderError, CoreError, ElaborationError as PyElaborationError,
    ElaborationStateError, ElaborationValueError, KernelError as PyKernelError, KernelStateError,
    KernelTypeError, KernelValueError,
};

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    handler::register(m)?;

    Ok(())
}
