pub mod domain;
pub mod handler;

pub use domain::{ErrorCategory, KernelError, StateError};
pub use handler::{
    BuilderError, CoreError, ElaborationError, ElaborationStateError, KernelError as PyKernelError,
    KernelStateError, KernelTypeError, KernelValueError,
};

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    handler::register(m)?;

    Ok(())
}
