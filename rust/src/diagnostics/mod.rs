pub mod logging;

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    logging::register(m)?;
    Ok(())
}
