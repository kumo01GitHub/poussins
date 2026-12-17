use pyo3::prelude::*;

pub mod ast;
pub mod builders;
pub mod diagnostics;
pub mod elaborator;
pub mod environment;
pub mod error;
pub mod kernel;
pub mod state;

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    ast::register(m)?;
    builders::register(m)?;
    environment::register(m)?;
    state::register(m)?;
    elaborator::register(m)?;
    error::register(m)?;
    diagnostics::register(m)?;

    Ok(())
}
