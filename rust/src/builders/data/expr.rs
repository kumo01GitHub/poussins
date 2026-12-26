//! Bidirectional conversion between `Expr` and its tuple data form.

use std::sync::Arc;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::ast::bigint::{IntValue, NatValue};
use crate::ast::expr::{Expr, Literal};

pub(crate) fn to_py_data<'py>(py: Python<'py>, expr: &Expr) -> PyResult<Py<PyAny>> {
    let fields: Vec<Py<PyAny>> = match expr {
        Expr::Sort(sort) => vec![
            "sort".into_pyobject(py)?.unbind().into_any(),
            super::univ_level::to_py_data(py, &sort.level)?,
        ],
        Expr::FVar(var) => vec![
            "fvar".into_pyobject(py)?.unbind().into_any(),
            var.name.clone().into_pyobject(py)?.unbind().into_any(),
        ],
        Expr::BVar(var) => vec![
            "bvar".into_pyobject(py)?.unbind().into_any(),
            var.idx.into_pyobject(py)?.unbind().into_any(),
        ],
        Expr::Const(constant) => {
            let levels = constant
                .levels
                .iter()
                .map(|level| super::univ_level::to_py_data(py, level))
                .collect::<PyResult<Vec<_>>>()?;
            vec![
                "const".into_pyobject(py)?.unbind().into_any(),
                constant.name.clone().into_pyobject(py)?.unbind().into_any(),
                PyTuple::new(py, levels)?.unbind().into_any(),
            ]
        }
        Expr::App(app) => vec![
            "app".into_pyobject(py)?.unbind().into_any(),
            to_py_data(py, &app.f)?,
            to_py_data(py, &app.arg)?,
        ],
        Expr::Lam(lam) => vec![
            "lam".into_pyobject(py)?.unbind().into_any(),
            lam.var.clone().into_pyobject(py)?.unbind().into_any(),
            to_py_data(py, &lam.t)?,
            to_py_data(py, &lam.body)?,
        ],
        Expr::Pi(pi) => vec![
            "pi".into_pyobject(py)?.unbind().into_any(),
            pi.var.clone().into_pyobject(py)?.unbind().into_any(),
            to_py_data(py, &pi.t)?,
            to_py_data(py, &pi.body)?,
        ],
        Expr::Let(let_expr) => vec![
            "let".into_pyobject(py)?.unbind().into_any(),
            let_expr.var.clone().into_pyobject(py)?.unbind().into_any(),
            to_py_data(py, &let_expr.t)?,
            to_py_data(py, &let_expr.value)?,
            to_py_data(py, &let_expr.body)?,
        ],
        Expr::Lit(lit) => match &lit.lit {
            Literal::Nat(value) => vec![
                "lit_nat".into_pyobject(py)?.unbind().into_any(),
                value.to_py(py)?.unbind(),
            ],
            Literal::Int(value) => vec![
                "lit_int".into_pyobject(py)?.unbind().into_any(),
                value.to_py(py)?.unbind(),
            ],
            Literal::Float(bits) => vec![
                "lit_float".into_pyobject(py)?.unbind().into_any(),
                (*bits).into_pyobject(py)?.unbind().into_any(),
            ],
            Literal::String(value) => vec![
                "lit_string".into_pyobject(py)?.unbind().into_any(),
                PyTuple::new(py, value.iter().copied())?.unbind().into_any(),
            ],
        },
        Expr::MVar(var) => vec![
            "mvar".into_pyobject(py)?.unbind().into_any(),
            var.id.clone().into_pyobject(py)?.unbind().into_any(),
        ],
    };
    Ok(PyTuple::new(py, fields)?.unbind().into_any())
}

pub(crate) fn from_py_data(data: &Bound<'_, PyAny>) -> PyResult<Expr> {
    let fields = data.extract::<Vec<Py<PyAny>>>()?;
    let Some(tag) = fields.first() else {
        return Err(PyTypeError::new_err("Expression data cannot be empty"));
    };
    let py = data.py();
    let tag = tag.bind(py).extract::<String>()?;
    let child = |index: usize| -> PyResult<Expr> {
        let item = fields
            .get(index)
            .ok_or_else(|| PyTypeError::new_err("Incomplete expression data"))?;
        from_py_data(item.bind(py))
    };
    let text = |index: usize| -> PyResult<String> {
        fields
            .get(index)
            .ok_or_else(|| PyTypeError::new_err("Incomplete expression data"))?
            .bind(py)
            .extract()
    };
    match tag.as_str() {
        "sort" if fields.len() == 2 => Ok(Expr::sort(super::univ_level::from_py_data(
            fields[1].bind(py),
        )?)),
        "fvar" if fields.len() == 2 => Ok(Expr::fvar(text(1)?)),
        "bvar" if fields.len() == 2 => Ok(Expr::bvar(fields[1].bind(py).extract()?)),
        "const" if fields.len() == 3 => {
            let levels = fields[2]
                .bind(py)
                .extract::<Vec<Py<PyAny>>>()?
                .iter()
                .map(|level| super::univ_level::from_py_data(level.bind(py)))
                .collect::<PyResult<Vec<_>>>()?;
            Ok(Expr::const_(text(1)?, levels))
        }
        "app" if fields.len() == 3 => Ok(Expr::app(Arc::new(child(1)?), Arc::new(child(2)?))),
        "lam" if fields.len() == 4 => Ok(Expr::lam(
            text(1)?,
            Arc::new(child(2)?),
            Arc::new(child(3)?),
        )),
        "pi" if fields.len() == 4 => {
            Ok(Expr::pi(text(1)?, Arc::new(child(2)?), Arc::new(child(3)?)))
        }
        "let" if fields.len() == 5 => Ok(Expr::let_(
            text(1)?,
            Arc::new(child(2)?),
            Arc::new(child(3)?),
            Arc::new(child(4)?),
        )),
        "lit_nat" if fields.len() == 2 => Ok(Expr::lit(Literal::Nat(NatValue::from_py(
            fields[1].bind(py),
        )?))),
        "lit_int" if fields.len() == 2 => Ok(Expr::lit(Literal::Int(IntValue::from_py(
            fields[1].bind(py),
        )?))),
        "lit_float" if fields.len() == 2 => {
            Ok(Expr::lit(Literal::Float(fields[1].bind(py).extract()?)))
        }
        "lit_string" if fields.len() == 2 => {
            let code_points = fields[1].bind(py).extract::<Vec<u32>>()?;
            Literal::string(code_points).map(Expr::lit).ok_or_else(|| {
                PyValueError::new_err("Invalid Unicode code point in string literal data")
            })
        }
        "mvar" if fields.len() == 2 => Ok(Expr::mvar(text(1)?)),
        _ => Err(PyTypeError::new_err("Invalid expression data")),
    }
}

#[pyfunction(name = "_expr_to_data")]
pub(crate) fn py_expr_to_data(py: Python<'_>, expr: Expr) -> PyResult<Py<PyAny>> {
    to_py_data(py, &expr)
}

#[pyfunction(name = "_expr_from_data")]
pub(crate) fn py_expr_from_data(data: &Bound<'_, PyAny>) -> PyResult<Expr> {
    from_py_data(data)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(py_expr_to_data, m)?)?;
    m.add_function(wrap_pyfunction!(py_expr_from_data, m)?)?;
    Ok(())
}
