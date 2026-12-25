pub mod data;
pub mod environment;
pub mod expr;
pub mod goal;
pub mod preset;
pub mod primitive;
pub mod univ_level;

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    univ_level::register(m)?;
    expr::register(m)?;
    goal::register(m)?;
    environment::register(m)?;
    primitive::register(m)?;
    preset::register(m)?;
    data::register(m)?;

    Ok(())
}
