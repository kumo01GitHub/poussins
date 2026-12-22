//! Bidirectional conversion between `UnivLevel` and its tuple data form.

use std::sync::Arc;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::ast::univ_level::UnivLevel;

pub(crate) fn to_py_data<'py>(py: Python<'py>, level: &UnivLevel) -> PyResult<Py<PyAny>> {
    let fields: Vec<Py<PyAny>> = match level {
        UnivLevel::Zero(_) => vec!["zero".into_pyobject(py)?.unbind().into_any()],
        UnivLevel::Succ(succ) => vec![
            "succ".into_pyobject(py)?.unbind().into_any(),
            to_py_data(py, &succ.pred)?,
        ],
        UnivLevel::Param(param) => vec![
            "param".into_pyobject(py)?.unbind().into_any(),
            param.name.clone().into_pyobject(py)?.unbind().into_any(),
        ],
        UnivLevel::Max(max) => vec![
            "max".into_pyobject(py)?.unbind().into_any(),
            to_py_data(py, &max.left)?,
            to_py_data(py, &max.right)?,
        ],
    };
    Ok(PyTuple::new(py, fields)?.unbind().into_any())
}

pub(crate) fn from_py_data(data: &Bound<'_, PyAny>) -> PyResult<UnivLevel> {
    let fields = data.extract::<Vec<Py<PyAny>>>()?;
    let Some(tag) = fields.first() else {
        return Err(PyTypeError::new_err("Universe level data cannot be empty"));
    };
    let tag = tag.bind(data.py()).extract::<String>()?;
    let child = |index: usize| -> PyResult<UnivLevel> {
        let item = fields
            .get(index)
            .ok_or_else(|| PyTypeError::new_err("Incomplete universe level data"))?;
        from_py_data(item.bind(data.py()))
    };
    match tag.as_str() {
        "zero" if fields.len() == 1 => Ok(UnivLevel::zero()),
        "succ" if fields.len() == 2 => Ok(UnivLevel::succ(Arc::new(child(1)?))),
        "param" if fields.len() == 2 => Ok(UnivLevel::param(
            fields[1].bind(data.py()).extract::<String>()?,
        )),
        "max" if fields.len() == 3 => Ok(UnivLevel::max(Arc::new(child(1)?), Arc::new(child(2)?))),
        _ => Err(PyTypeError::new_err("Invalid universe level data")),
    }
}

#[pyfunction(name = "_univ_level_to_data")]
pub(crate) fn py_univ_level_to_data(
    py: Python<'_>,
    level: crate::ast::univ_level::UnivLevelInput,
) -> PyResult<Py<PyAny>> {
    let level = crate::ast::univ_level::try_build_univ_level(level)?;
    to_py_data(py, &level)
}

#[pyfunction(name = "_univ_level_from_data")]
pub(crate) fn py_univ_level_from_data(data: &Bound<'_, PyAny>) -> PyResult<UnivLevel> {
    from_py_data(data)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(py_univ_level_to_data, m)?)?;
    m.add_function(wrap_pyfunction!(py_univ_level_from_data, m)?)?;
    Ok(())
}
