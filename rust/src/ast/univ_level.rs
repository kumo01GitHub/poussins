use std::sync::Arc;
use std::{fmt, fmt::Display};

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyTuple};

// ---------------------------------------------------------------------------
// Struct variants (each is a #[pyclass] exposed to Python)
// ---------------------------------------------------------------------------

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UnivLevelZero;

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct UnivLevelSucc {
    pub pred: Arc<UnivLevel>,
}

impl PartialEq for UnivLevelSucc {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.pred, &other.pred) || self.pred == other.pred
    }
}
impl Eq for UnivLevelSucc {}

impl std::hash::Hash for UnivLevelSucc {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.pred.hash(state);
    }
}

#[pymethods]
impl UnivLevelSucc {
    #[getter]
    fn pred(&self) -> UnivLevel {
        (*self.pred).clone()
    }

    fn __str__(&self) -> String {
        UnivLevel::Succ(Arc::new(self.clone())).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UnivLevelParam {
    #[pyo3(get)]
    pub name: String,
}

#[pymethods]
impl UnivLevelParam {
    fn __str__(&self) -> String {
        UnivLevel::Param(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct UnivLevelMax {
    pub left: Arc<UnivLevel>,
    pub right: Arc<UnivLevel>,
}

impl PartialEq for UnivLevelMax {
    fn eq(&self, other: &Self) -> bool {
        (Arc::ptr_eq(&self.left, &other.left) || self.left == other.left)
            && (Arc::ptr_eq(&self.right, &other.right) || self.right == other.right)
    }
}
impl Eq for UnivLevelMax {}

impl std::hash::Hash for UnivLevelMax {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.left.hash(state);
        self.right.hash(state);
    }
}

#[pymethods]
impl UnivLevelMax {
    #[getter]
    fn left(&self) -> UnivLevel {
        (*self.left).clone()
    }

    #[getter]
    fn right(&self) -> UnivLevel {
        (*self.right).clone()
    }

    fn __str__(&self) -> String {
        UnivLevel::Max(Arc::new(self.clone())).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct UnivLevelIMax {
    pub left: Arc<UnivLevel>,
    pub right: Arc<UnivLevel>,
}

impl PartialEq for UnivLevelIMax {
    fn eq(&self, other: &Self) -> bool {
        (Arc::ptr_eq(&self.left, &other.left) || self.left == other.left)
            && (Arc::ptr_eq(&self.right, &other.right) || self.right == other.right)
    }
}
impl Eq for UnivLevelIMax {}

impl std::hash::Hash for UnivLevelIMax {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.left.hash(state);
        self.right.hash(state);
    }
}

#[pymethods]
impl UnivLevelIMax {
    #[getter]
    fn left(&self) -> UnivLevel {
        (*self.left).clone()
    }

    #[getter]
    fn right(&self) -> UnivLevel {
        (*self.right).clone()
    }

    fn __str__(&self) -> String {
        UnivLevel::IMax(Arc::new(self.clone())).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

// ---------------------------------------------------------------------------
// UnivLevel enum — mirrors the Expr pattern
// ---------------------------------------------------------------------------

/// Universe level.
///
/// - `Zero`               — Level 0.
/// - `Succ(Arc<…>)`       — Successor of a level.
/// - `Param(…)`           — Named universe parameter.
/// - `Max(Arc<…>)`        — Maximum of two levels.
/// - `IMax(Arc<…>)`       — Impredicative maximum of two levels.
#[derive(Clone, Debug)]
pub enum UnivLevel {
    Zero(UnivLevelZero),
    Succ(Arc<UnivLevelSucc>),
    Param(UnivLevelParam),
    Max(Arc<UnivLevelMax>),
    IMax(Arc<UnivLevelIMax>),
}

impl UnivLevel {
    /// Create the zero universe level.
    pub fn zero() -> Self {
        Self::Zero(UnivLevelZero)
    }

    /// Create a successor universe level.
    pub fn succ(pred: Arc<UnivLevel>) -> Self {
        Self::Succ(Arc::new(UnivLevelSucc { pred }))
    }

    /// Create a named universe parameter.
    pub fn param(name: impl Into<String>) -> Self {
        Self::Param(UnivLevelParam { name: name.into() })
    }

    /// Create a max universe level.
    pub fn max(left: Arc<UnivLevel>, right: Arc<UnivLevel>) -> Self {
        Self::Max(Arc::new(UnivLevelMax { left, right }))
    }

    /// Create an imax universe level.
    pub fn imax(left: Arc<UnivLevel>, right: Arc<UnivLevel>) -> Self {
        Self::IMax(Arc::new(UnivLevelIMax { left, right }))
    }
}

impl PartialEq for UnivLevel {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Zero(a), Self::Zero(b)) => a == b,
            (Self::Succ(a), Self::Succ(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Param(a), Self::Param(b)) => a == b,
            (Self::Max(a), Self::Max(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::IMax(a), Self::IMax(b)) => Arc::ptr_eq(a, b) || a == b,
            _ => false,
        }
    }
}

impl Eq for UnivLevel {}

impl std::hash::Hash for UnivLevel {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Zero(z) => z.hash(state),
            Self::Succ(s) => s.hash(state),
            Self::Param(p) => p.hash(state),
            Self::Max(m) => m.hash(state),
            Self::IMax(im) => im.hash(state),
        }
    }
}

impl Display for UnivLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const MAX_DISPLAY_TASKS: usize = 250_000;
        enum Task<'a> {
            Level(&'a UnivLevel),
            Text(&'static str),
            Number(u64),
        }

        let mut tasks = vec![Task::Level(self)];
        let mut processed_tasks = 0usize;
        while let Some(task) = tasks.pop() {
            processed_tasks += 1;
            if processed_tasks > MAX_DISPLAY_TASKS {
                write!(f, "…")?;
                break;
            }
            match task {
                Task::Level(level) => match level {
                    UnivLevel::Zero(_) => write!(f, "0")?,
                    UnivLevel::Succ(_) => {
                        let mut current = level;
                        let mut offset = 0u64;
                        while let UnivLevel::Succ(succ) = current {
                            offset += 1;
                            current = &succ.pred;
                        }
                        match current {
                            UnivLevel::Zero(_) => write!(f, "{offset}")?,
                            _ => {
                                tasks.push(Task::Text(")"));
                                tasks.push(Task::Number(offset));
                                tasks.push(Task::Text(" + "));
                                tasks.push(Task::Level(current));
                                tasks.push(Task::Text("("));
                            }
                        }
                    }
                    UnivLevel::Param(param) => write!(f, "{}", param.name)?,
                    UnivLevel::Max(max) => {
                        if Arc::ptr_eq(&max.left, &max.right) {
                            tasks.push(Task::Level(&max.left));
                            continue;
                        }
                        tasks.push(Task::Text(")"));
                        tasks.push(Task::Level(&max.right));
                        tasks.push(Task::Text(", "));
                        tasks.push(Task::Level(&max.left));
                        tasks.push(Task::Text("max("));
                    }
                    UnivLevel::IMax(imax) => {
                        tasks.push(Task::Text(")"));
                        tasks.push(Task::Level(&imax.right));
                        tasks.push(Task::Text(", "));
                        tasks.push(Task::Level(&imax.left));
                        tasks.push(Task::Text("imax("));
                    }
                },
                Task::Text(text) => write!(f, "{text}")?,
                Task::Number(value) => write!(f, "{value}")?,
            }
        }
        Ok(())
    }
}

#[pymethods]
impl UnivLevelZero {
    fn __str__(&self) -> String {
        UnivLevel::Zero(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

// ---------------------------------------------------------------------------
// Iterative Drop — prevents stack overflow on deeply nested levels
// ---------------------------------------------------------------------------

impl Drop for UnivLevel {
    fn drop(&mut self) {
        fn push_children(lvl: &mut UnivLevel, stack: &mut Vec<UnivLevel>) {
            match lvl {
                UnivLevel::Succ(s) => {
                    if let Some(inner_s) = Arc::get_mut(s) {
                        if let Some(inner) = Arc::get_mut(&mut inner_s.pred) {
                            // Replace the child with a trivial sentinel before pushing
                            // so the original Arc drops without recursion.
                            stack.push(std::mem::replace(inner, UnivLevel::zero()));
                        }
                    }
                }
                UnivLevel::Max(m) => {
                    if let Some(inner_m) = Arc::get_mut(m) {
                        if let Some(inner) = Arc::get_mut(&mut inner_m.left) {
                            stack.push(std::mem::replace(inner, UnivLevel::zero()));
                        }
                        if let Some(inner) = Arc::get_mut(&mut inner_m.right) {
                            stack.push(std::mem::replace(inner, UnivLevel::zero()));
                        }
                    }
                }
                UnivLevel::IMax(im) => {
                    if let Some(inner_im) = Arc::get_mut(im) {
                        if let Some(inner) = Arc::get_mut(&mut inner_im.left) {
                            stack.push(std::mem::replace(inner, UnivLevel::zero()));
                        }
                        if let Some(inner) = Arc::get_mut(&mut inner_im.right) {
                            stack.push(std::mem::replace(inner, UnivLevel::zero()));
                        }
                    }
                }
                UnivLevel::Zero(_) | UnivLevel::Param(_) => {}
            }
        }

        let mut stack = Vec::new();
        push_children(self, &mut stack);
        while let Some(mut node) = stack.pop() {
            push_children(&mut node, &mut stack);
        }
    }
}

// ---------------------------------------------------------------------------
// IntoPyObject — converts UnivLevel → Python object (the struct IS the pyclass)
// ---------------------------------------------------------------------------

impl<'py> IntoPyObject<'py> for UnivLevel {
    type Target = PyAny;
    type Output = Bound<'py, Self::Target>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        match self {
            UnivLevel::Zero(ref z) => z.clone().into_pyobject(py).map(Bound::into_any),
            UnivLevel::Succ(ref s) => (**s).clone().into_pyobject(py).map(Bound::into_any),
            UnivLevel::Param(ref p) => p.clone().into_pyobject(py).map(Bound::into_any),
            UnivLevel::Max(ref m) => (**m).clone().into_pyobject(py).map(Bound::into_any),
            UnivLevel::IMax(ref im) => (**im).clone().into_pyobject(py).map(Bound::into_any),
        }
    }
}

// ---------------------------------------------------------------------------
// FromPyObject — converts Python object → UnivLevel via PyRef extraction
// ---------------------------------------------------------------------------

#[derive(FromPyObject)]
#[allow(dead_code)]
enum PyUnivLevelRef<'py> {
    Zero(PyRef<'py, UnivLevelZero>),
    Succ(PyRef<'py, UnivLevelSucc>),
    Param(PyRef<'py, UnivLevelParam>),
    Max(PyRef<'py, UnivLevelMax>),
    IMax(PyRef<'py, UnivLevelIMax>),
}

impl<'a, 'py> FromPyObject<'a, 'py> for UnivLevel {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        match ob.extract::<PyUnivLevelRef<'py>>() {
            Ok(r) => match r {
                PyUnivLevelRef::Zero(_) => Ok(UnivLevel::Zero(UnivLevelZero)),
                PyUnivLevelRef::Succ(s) => Ok(UnivLevel::Succ(Arc::new((*s).clone()))),
                PyUnivLevelRef::Param(p) => Ok(UnivLevel::Param((*p).clone())),
                PyUnivLevelRef::Max(m) => Ok(UnivLevel::Max(Arc::new((*m).clone()))),
                PyUnivLevelRef::IMax(im) => Ok(UnivLevel::IMax(Arc::new((*im).clone()))),
            },
            Err(_) => {
                let type_name = ob.get_type().name()?;
                Err(PyTypeError::new_err(format!(
                    "Expected a UnivLevel variant (UnivLevelZero, UnivLevelSucc, \
                     UnivLevelParam, UnivLevelMax, UnivLevelIMax), got {type_name}"
                )))
            }
        }
    }
}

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
        UnivLevel::IMax(imax) => vec![
            "imax".into_pyobject(py)?.unbind().into_any(),
            to_py_data(py, &imax.left)?,
            to_py_data(py, &imax.right)?,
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
        "imax" if fields.len() == 3 => {
            Ok(UnivLevel::imax(Arc::new(child(1)?), Arc::new(child(2)?)))
        }
        _ => Err(PyTypeError::new_err("Invalid universe level data")),
    }
}

#[pyfunction(name = "_univ_level_to_data")]
fn py_univ_level_to_data(
    py: Python<'_>,
    level: crate::builders::univ_level::UnivLevelInput,
) -> PyResult<Py<PyAny>> {
    let level = crate::builders::univ_level::try_build_univ_level(level)?;
    to_py_data(py, &level)
}

#[pyfunction(name = "_univ_level_from_data")]
fn py_univ_level_from_data(data: &Bound<'_, PyAny>) -> PyResult<UnivLevel> {
    from_py_data(data)
}

// ---------------------------------------------------------------------------
// Module registration
// ---------------------------------------------------------------------------

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<UnivLevelZero>()?;
    m.add_class::<UnivLevelSucc>()?;
    m.add_class::<UnivLevelParam>()?;
    m.add_class::<UnivLevelMax>()?;
    m.add_class::<UnivLevelIMax>()?;
    m.add_function(wrap_pyfunction!(py_univ_level_to_data, m)?)?;
    m.add_function(wrap_pyfunction!(py_univ_level_from_data, m)?)?;
    Ok(())
}
