pub mod goal;
pub mod session;
pub mod snapshot;

pub use goal::{Goal, LocalDecl};
pub use session::Session;
pub use snapshot::Snapshot;

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<LocalDecl>()?;
    goal::register(m)?;

    Ok(())
}
