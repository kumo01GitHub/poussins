use std::sync::{Arc, LazyLock};
use std::{fmt, fmt::Display};

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyBool, PyBytes, PyInt, PyString, PyTuple};

use super::univ_level;

/// Largest Unicode code point. Lone surrogates (`0xD800..=0xDFFF`) are
/// ordinary code points here: `String` is a list of code points, matching
/// Python `str` values, and encodability is a predicate on strings rather
/// than a restriction of the type.
pub const UNICODE_CODE_POINT_MAX: u32 = 0x10_FFFF;

#[derive(Clone, Debug)]
pub enum Literal {
    Nat(u64),
    /// A `String` literal: a sequence of Unicode code points, each
    /// `<= UNICODE_CODE_POINT_MAX`. This is the compact representation of
    /// `List UnicodeCodePoint` constructor form.
    String(Vec<u32>),
}

impl Literal {
    pub fn string(code_points: Vec<u32>) -> Option<Self> {
        if code_points.iter().all(|&c| c <= UNICODE_CODE_POINT_MAX) {
            Some(Self::String(code_points))
        } else {
            None
        }
    }
}

/// Format code points as a quoted string, escaping lone surrogates and
/// control characters so the result is always printable.
pub fn format_code_points(code_points: &[u32]) -> String {
    let mut out = String::from("\"");
    for &code in code_points {
        match char::from_u32(code) {
            Some(ch) => out.extend(ch.escape_debug()),
            None => out.push_str(&format!("\\u{{{code:x}}}")),
        }
    }
    out.push('"');
    out
}

fn code_points_to_py<'py>(py: Python<'py>, code_points: &[u32]) -> PyResult<Bound<'py, PyAny>> {
    let mut bytes = Vec::with_capacity(code_points.len() * 4);
    for code in code_points {
        bytes.extend_from_slice(&code.to_le_bytes());
    }
    PyBytes::new(py, &bytes).call_method1("decode", ("utf-32-le", "surrogatepass"))
}

fn code_points_from_py(ob: &Bound<'_, PyAny>) -> PyResult<Vec<u32>> {
    let bytes = ob
        .call_method1("encode", ("utf-32-le", "surrogatepass"))?
        .extract::<Vec<u8>>()?;
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| u32::from_le_bytes(*chunk))
        .collect())
}

impl PartialEq for Literal {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nat(a), Self::Nat(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Literal {}

impl std::hash::Hash for Literal {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Nat(n) => n.hash(state),
            Self::String(s) => s.hash(state),
        }
    }
}

impl Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Nat(n) => write!(f, "Nat({n})"),
            Literal::String(s) => write!(f, "String({})", format_code_points(s)),
        }
    }
}

impl<'py> IntoPyObject<'py> for Literal {
    type Target = PyAny;
    type Output = Bound<'py, Self::Target>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        match self {
            Literal::Nat(val) => Ok(val.into_pyobject(py)?.into_any()),
            Literal::String(val) => code_points_to_py(py, &val),
        }
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for Literal {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if ob.is_instance_of::<PyBool>() {
            Err(PyTypeError::new_err(
                "Expected int (non-negative) or str for Literal, got bool",
            ))
        } else if ob.is_instance_of::<PyInt>() {
            let val = ob.extract::<u64>().map_err(|_| {
                PyValueError::new_err(
                    "Natural number literal must be a non-negative integer within u64 range.",
                )
            })?;
            Ok(Literal::Nat(val))
        } else if ob.is_instance_of::<PyString>() {
            Ok(Literal::String(code_points_from_py(&ob)?))
        } else {
            let type_name = ob.get_type().name()?;
            Err(PyTypeError::new_err(format!(
                "Expected int (non-negative) or str for Literal, got {type_name}"
            )))
        }
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ESort {
    #[pyo3(get)]
    pub level: univ_level::UnivLevel,
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EFVar {
    #[pyo3(get)]
    pub name: String,
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EBVar {
    #[pyo3(get)]
    pub idx: usize,
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EConst {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub levels: Vec<univ_level::UnivLevel>,
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct EApp {
    pub f: Arc<Expr>,
    pub arg: Arc<Expr>,
    pub loose_bvars: usize,
}

impl PartialEq for EApp {
    fn eq(&self, other: &Self) -> bool {
        self.loose_bvars == other.loose_bvars
            && (Arc::ptr_eq(&self.f, &other.f) || self.f == other.f)
            && (Arc::ptr_eq(&self.arg, &other.arg) || self.arg == other.arg)
    }
}
impl Eq for EApp {}

impl std::hash::Hash for EApp {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.f.hash(state);
        self.arg.hash(state);
    }
}

#[pymethods]
impl EApp {
    #[getter]
    fn f(&self) -> Expr {
        (*self.f).clone()
    }

    #[getter]
    fn arg(&self) -> Expr {
        (*self.arg).clone()
    }

    fn __str__(&self) -> String {
        Expr::App(Arc::new(self.clone())).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct ELam {
    #[pyo3(get)]
    pub var: String,
    pub t: Arc<Expr>,
    pub body: Arc<Expr>,
    pub loose_bvars: usize,
}

impl PartialEq for ELam {
    fn eq(&self, other: &Self) -> bool {
        self.var == other.var
            && self.loose_bvars == other.loose_bvars
            && (Arc::ptr_eq(&self.t, &other.t) || self.t == other.t)
            && (Arc::ptr_eq(&self.body, &other.body) || self.body == other.body)
    }
}
impl Eq for ELam {}

impl std::hash::Hash for ELam {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.var.hash(state);
        self.t.hash(state);
        self.body.hash(state);
    }
}

#[pymethods]
impl ELam {
    #[getter]
    fn t(&self) -> Expr {
        (*self.t).clone()
    }

    #[getter]
    fn body(&self) -> Expr {
        (*self.body).clone()
    }

    fn __str__(&self) -> String {
        Expr::Lam(Arc::new(self.clone())).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct EPi {
    #[pyo3(get)]
    pub var: String,
    pub t: Arc<Expr>,
    pub body: Arc<Expr>,
    pub loose_bvars: usize,
}

impl PartialEq for EPi {
    fn eq(&self, other: &Self) -> bool {
        self.var == other.var
            && self.loose_bvars == other.loose_bvars
            && (Arc::ptr_eq(&self.t, &other.t) || self.t == other.t)
            && (Arc::ptr_eq(&self.body, &other.body) || self.body == other.body)
    }
}
impl Eq for EPi {}

impl std::hash::Hash for EPi {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.var.hash(state);
        self.t.hash(state);
        self.body.hash(state);
    }
}

#[pymethods]
impl EPi {
    #[getter]
    fn t(&self) -> Expr {
        (*self.t).clone()
    }

    #[getter]
    fn body(&self) -> Expr {
        (*self.body).clone()
    }

    fn __str__(&self) -> String {
        Expr::Pi(Arc::new(self.clone())).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct ELet {
    #[pyo3(get)]
    pub var: String,
    pub t: Arc<Expr>,
    pub value: Arc<Expr>,
    pub body: Arc<Expr>,
    pub loose_bvars: usize,
}

impl PartialEq for ELet {
    fn eq(&self, other: &Self) -> bool {
        self.var == other.var
            && self.loose_bvars == other.loose_bvars
            && (Arc::ptr_eq(&self.t, &other.t) || self.t == other.t)
            && (Arc::ptr_eq(&self.value, &other.value) || self.value == other.value)
            && (Arc::ptr_eq(&self.body, &other.body) || self.body == other.body)
    }
}
impl Eq for ELet {}

impl std::hash::Hash for ELet {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.var.hash(state);
        self.t.hash(state);
        self.value.hash(state);
        self.body.hash(state);
    }
}

#[pymethods]
impl ELet {
    #[getter]
    fn t(&self) -> Expr {
        (*self.t).clone()
    }

    #[getter]
    fn value(&self) -> Expr {
        (*self.value).clone()
    }

    #[getter]
    fn body(&self) -> Expr {
        (*self.body).clone()
    }

    fn __str__(&self) -> String {
        Expr::Let(Arc::new(self.clone())).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ELit {
    pub lit: Literal,
}

#[pymethods]
impl ELit {
    #[getter]
    fn lit(&self) -> Literal {
        self.lit.clone()
    }

    fn __str__(&self) -> String {
        Expr::Lit(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EMVar {
    #[pyo3(get)]
    pub id: String,
}

#[pymethods]
impl EMVar {
    fn __str__(&self) -> String {
        Expr::MVar(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

/// Expression
///
/// - Sort(ESort)    --- The type of types at universe level `u`.
/// - FVar(EFVar)    --- Free variable with name `name`.
/// - BVar(EBVar)    --- Bound variable with de Bruijn index `idx`.
/// - Const(EConst)  --- Constant with name `name` and universe levels `levels`.
/// - App(Arc<EApp>) --- Application of function `f` to argument `arg`.
/// - Lam(Arc<ELam>) --- Lambda abstraction with variable `var`, type `t`, and body `body`.
/// - Pi(Arc<EPi>)   --- Dependent function type with variable `var`, type `t`, and body `body`.
/// - Let(Arc<ELet>) --- Let binding with variable `var`, type `t`, value `value`, and body `body`.
/// - Lit(ELit)      --- Literal value `lit`.
/// - MVar(EMVar)    --- Metavariable with identifier `id`.
#[derive(Clone, Debug)]
pub enum Expr {
    Sort(ESort),
    FVar(EFVar),
    BVar(EBVar),
    Const(EConst),
    App(Arc<EApp>),
    Lam(Arc<ELam>),
    Pi(Arc<EPi>),
    Let(Arc<ELet>),
    Lit(ELit),
    MVar(EMVar),
}

impl Expr {
    /// Return the loose de Bruijn variable range of this expression.
    ///
    /// If `range == 0`, the expression contains no loose bound variables (it is closed).
    /// If `range > 0`, all loose bound variables in this expression satisfy `idx < range`.
    #[inline]
    pub fn loose_bvar_range(&self) -> usize {
        match self {
            Self::BVar(b) => b.idx + 1,
            Self::App(a) => a.loose_bvars,
            Self::Lam(l) => l.loose_bvars,
            Self::Pi(p) => p.loose_bvars,
            Self::Let(l) => l.loose_bvars,
            Self::Lit(el) => match &el.lit {
                Literal::Nat(_) | Literal::String(_) => 0,
            },
            Self::Sort(_) | Self::FVar(_) | Self::Const(_) | Self::MVar(_) => 0,
        }
    }

    pub fn sort(level: univ_level::UnivLevel) -> Self {
        Self::Sort(ESort { level })
    }

    pub fn fvar(name: impl Into<String>) -> Self {
        Self::FVar(EFVar { name: name.into() })
    }

    pub fn bvar(idx: usize) -> Self {
        Self::BVar(EBVar { idx })
    }

    pub fn const_(name: impl Into<String>, levels: Vec<univ_level::UnivLevel>) -> Self {
        Self::Const(EConst {
            name: name.into(),
            levels,
        })
    }

    pub fn app(f: Arc<Expr>, arg: Arc<Expr>) -> Self {
        let loose_bvars = f.loose_bvar_range().max(arg.loose_bvar_range());
        Self::App(Arc::new(EApp {
            f,
            arg,
            loose_bvars,
        }))
    }

    pub fn lam(var: impl Into<String>, t: Arc<Expr>, body: Arc<Expr>) -> Self {
        let loose_bvars = t
            .loose_bvar_range()
            .max(body.loose_bvar_range().saturating_sub(1));
        Self::Lam(Arc::new(ELam {
            var: var.into(),
            t,
            body,
            loose_bvars,
        }))
    }

    pub fn pi(var: impl Into<String>, t: Arc<Expr>, body: Arc<Expr>) -> Self {
        let loose_bvars = t
            .loose_bvar_range()
            .max(body.loose_bvar_range().saturating_sub(1));
        Self::Pi(Arc::new(EPi {
            var: var.into(),
            t,
            body,
            loose_bvars,
        }))
    }

    pub fn let_(var: impl Into<String>, t: Arc<Expr>, value: Arc<Expr>, body: Arc<Expr>) -> Self {
        let loose_bvars = t
            .loose_bvar_range()
            .max(value.loose_bvar_range())
            .max(body.loose_bvar_range().saturating_sub(1));
        Self::Let(Arc::new(ELet {
            var: var.into(),
            t,
            value,
            body,
            loose_bvars,
        }))
    }

    pub fn lit(lit: Literal) -> Self {
        Self::Lit(ELit { lit })
    }

    pub fn mvar(id: impl Into<String>) -> Self {
        Self::MVar(EMVar { id: id.into() })
    }

    /// Decompose an application chain `f a1 a2 ... an` into `(head, [a1, a2, ..., an])`.
    pub fn decompose_app(&self) -> (&Expr, Vec<&Expr>) {
        let mut args = Vec::new();
        let mut curr = self;
        while let Expr::App(app) = curr {
            args.push(&*app.arg);
            curr = &*app.f;
        }
        args.reverse();
        (curr, args)
    }
}

impl PartialEq for Expr {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Sort(a), Self::Sort(b)) => a == b,
            (Self::FVar(a), Self::FVar(b)) => a == b,
            (Self::BVar(a), Self::BVar(b)) => a == b,
            (Self::Const(a), Self::Const(b)) => a == b,
            (Self::App(a), Self::App(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Lam(a), Self::Lam(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Pi(a), Self::Pi(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Let(a), Self::Let(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Lit(a), Self::Lit(b)) => a == b,
            (Self::MVar(a), Self::MVar(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Expr {}

impl std::hash::Hash for Expr {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Sort(s) => s.hash(state),
            Self::FVar(f) => f.hash(state),
            Self::BVar(b) => b.hash(state),
            Self::Const(c) => c.hash(state),
            Self::App(a) => a.hash(state),
            Self::Lam(l) => l.hash(state),
            Self::Pi(p) => p.hash(state),
            Self::Let(l) => l.hash(state),
            Self::Lit(l) => l.hash(state),
            Self::MVar(m) => m.hash(state),
        }
    }
}

impl Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_expr(f, self)
    }
}

enum ExprFmtTask<'a> {
    Expr(&'a Expr, u8),
    Sort(&'a ESort),
    Level(&'a univ_level::UnivLevel),
    Text(&'static str),
    Number(u64),
    PushBinder(&'a str),
    PopBinder,
}

fn fmt_expr(f: &mut fmt::Formatter<'_>, root: &Expr) -> fmt::Result {
    const MAX_DISPLAY_TASKS: usize = 250_000;
    const PREC_BINDER: u8 = 1;
    const PREC_APP: u8 = 2;
    const PREC_ATOM: u8 = 3;

    let mut tasks = vec![ExprFmtTask::Expr(root, 0)];
    let mut binders = Vec::new();
    let mut processed_tasks = 0usize;
    while let Some(task) = tasks.pop() {
        processed_tasks += 1;
        if processed_tasks > MAX_DISPLAY_TASKS {
            write!(f, "…")?;
            break;
        }
        match task {
            ExprFmtTask::Expr(expr, min_precedence) => {
                let nat = nat_value(expr);
                let string = string_value(expr);
                let precedence = match expr {
                    Expr::Lam(_) | Expr::Pi(_) | Expr::Let(_) => PREC_BINDER,
                    _ if nat.is_some() => PREC_ATOM,
                    _ if string.is_some() => PREC_ATOM,
                    Expr::App(_) => PREC_APP,
                    _ => PREC_ATOM,
                };
                let needs_parens = precedence < min_precedence;
                if needs_parens {
                    write!(f, "(")?;
                    tasks.push(ExprFmtTask::Text(")"));
                }

                match expr {
                    Expr::Sort(sort) => tasks.push(ExprFmtTask::Sort(sort)),
                    Expr::FVar(v) => write!(f, "{}", v.name)?,
                    Expr::BVar(v) => {
                        if v.idx < binders.len() {
                            write!(f, "{}", binders[binders.len() - 1 - v.idx])?;
                        } else {
                            write!(f, "#{}", v.idx)?;
                        }
                    }
                    _ if nat.is_some() => {
                        write!(f, "Nat({})", nat.unwrap())?;
                    }
                    _ if string.is_some() => {
                        write!(f, "String({})", format_code_points(&string.unwrap()))?;
                    }
                    Expr::Const(c) => {
                        write!(f, "{}", c.name)?;
                        if !c.levels.is_empty() {
                            write!(f, ".{{")?;
                            tasks.push(ExprFmtTask::Text("}"));
                            for (index, level) in c.levels.iter().enumerate().rev() {
                                tasks.push(ExprFmtTask::Level(level));
                                if index > 0 {
                                    tasks.push(ExprFmtTask::Text(", "));
                                }
                            }
                        }
                    }
                    Expr::App(_) => {
                        let (head, args) = expr.decompose_app();
                        for arg in args.into_iter().rev() {
                            tasks.push(ExprFmtTask::Expr(arg, PREC_ATOM));
                            tasks.push(ExprFmtTask::Text(" "));
                        }
                        tasks.push(ExprFmtTask::Expr(head, PREC_ATOM));
                    }
                    Expr::Lam(lam) => {
                        write!(f, "λ {} : ", lam.var)?;
                        tasks.push(ExprFmtTask::PopBinder);
                        tasks.push(ExprFmtTask::Expr(&lam.body, 0));
                        tasks.push(ExprFmtTask::PushBinder(&lam.var));
                        tasks.push(ExprFmtTask::Text(" => "));
                        tasks.push(ExprFmtTask::Expr(&lam.t, 0));
                    }
                    Expr::Pi(pi) => {
                        write!(f, "Π {} : ", pi.var)?;
                        tasks.push(ExprFmtTask::PopBinder);
                        tasks.push(ExprFmtTask::Expr(&pi.body, 0));
                        tasks.push(ExprFmtTask::PushBinder(&pi.var));
                        tasks.push(ExprFmtTask::Text(", "));
                        tasks.push(ExprFmtTask::Expr(&pi.t, 0));
                    }
                    Expr::Let(let_) => {
                        write!(f, "let {} : ", let_.var)?;
                        tasks.push(ExprFmtTask::PopBinder);
                        tasks.push(ExprFmtTask::Expr(&let_.body, 0));
                        tasks.push(ExprFmtTask::PushBinder(&let_.var));
                        tasks.push(ExprFmtTask::Text(" in "));
                        tasks.push(ExprFmtTask::Expr(&let_.value, 0));
                        tasks.push(ExprFmtTask::Text(" := "));
                        tasks.push(ExprFmtTask::Expr(&let_.t, 0));
                    }
                    Expr::Lit(lit) => write!(f, "{}", lit.lit)?,
                    Expr::MVar(v) => write!(f, "?{}", v.id)?,
                }
            }
            ExprFmtTask::Sort(sort) => {
                let mut level = &sort.level;
                let mut offset = 0;
                while let univ_level::UnivLevel::Succ(succ) = level {
                    offset += 1;
                    level = &succ.pred;
                }
                match level {
                    univ_level::UnivLevel::Zero(_) if offset == 0 => write!(f, "Prop")?,
                    univ_level::UnivLevel::Zero(_) => write!(f, "Type {}", offset - 1)?,
                    univ_level::UnivLevel::Param(param) if offset == 0 => {
                        write!(f, "Sort({})", param.name)?
                    }
                    univ_level::UnivLevel::Param(param) => {
                        write!(f, "Sort({} + {offset})", param.name)?
                    }
                    _ => {
                        write!(f, "Sort(")?;
                        tasks.push(ExprFmtTask::Text(")"));
                        tasks.push(ExprFmtTask::Level(level));
                    }
                }
            }
            ExprFmtTask::Level(level) => match level {
                univ_level::UnivLevel::Zero(_) => write!(f, "0")?,
                univ_level::UnivLevel::Succ(_) => {
                    let mut current = level;
                    let mut offset = 0u64;
                    while let univ_level::UnivLevel::Succ(succ) = current {
                        offset += 1;
                        current = &succ.pred;
                    }
                    match current {
                        univ_level::UnivLevel::Zero(_) => write!(f, "{offset}")?,
                        univ_level::UnivLevel::Param(param) => {
                            if offset == 0 {
                                write!(f, "{}", param.name)?;
                            } else {
                                write!(f, "({} + {offset})", param.name)?;
                            }
                        }
                        _ => {
                            write!(f, "(")?;
                            tasks.push(ExprFmtTask::Text(")"));
                            tasks.push(ExprFmtTask::Number(offset));
                            tasks.push(ExprFmtTask::Text(" + "));
                            tasks.push(ExprFmtTask::Level(current));
                        }
                    }
                }
                univ_level::UnivLevel::Param(param) => write!(f, "{}", param.name)?,
                univ_level::UnivLevel::Max(max) => {
                    if Arc::ptr_eq(&max.left, &max.right) {
                        tasks.push(ExprFmtTask::Level(&max.left));
                        continue;
                    }
                    tasks.push(ExprFmtTask::Text(")"));
                    tasks.push(ExprFmtTask::Level(&max.right));
                    tasks.push(ExprFmtTask::Text(", "));
                    tasks.push(ExprFmtTask::Level(&max.left));
                    tasks.push(ExprFmtTask::Text("max("));
                }
            },
            ExprFmtTask::Text(text) => write!(f, "{text}")?,
            ExprFmtTask::Number(value) => write!(f, "{value}")?,
            ExprFmtTask::PushBinder(name) => binders.push(name),
            ExprFmtTask::PopBinder => {
                binders.pop();
            }
        }
    }
    Ok(())
}

fn nat_value(expr: &Expr) -> Option<u64> {
    let mut current = expr;
    let mut successors = 0u64;
    loop {
        match current {
            Expr::Const(c) if c.name == "Nat.zero" => {
                return Some(successors);
            }
            Expr::Lit(lit) => {
                if let Literal::Nat(value) = lit.lit {
                    return successors.checked_add(value);
                }
                return None;
            }
            Expr::App(app) => {
                let Expr::Const(succ) = &*app.f else {
                    return None;
                };
                if succ.name != "Nat.succ" {
                    return None;
                }
                successors = successors.checked_add(1)?;
                current = &app.arg;
            }
            _ => return None,
        }
    }
}

fn is_unicode_code_point_const(expr: &Expr) -> bool {
    matches!(expr, Expr::Const(c) if c.name == "UnicodeCodePoint" && c.levels.is_empty())
}

/// Recognize `List UnicodeCodePoint` constructor form whose heads are
/// `UnicodeCodePoint.mk <code> <proof>`, returning the code points. This is
/// the constructor representation a `String` literal abbreviates.
fn string_value(expr: &Expr) -> Option<Vec<u32>> {
    let mut current = expr;
    let mut code_points = Vec::new();
    loop {
        // A literal tail folds into the constructor form before it, the
        // same way `Nat.succ` folds into a Nat literal in `nat_value`.
        // This is the shape iota peeling produces: one cons cell whose
        // tail is the remaining literal.
        if let Expr::Lit(lit) = current {
            if let Literal::String(rest) = &lit.lit {
                code_points.extend_from_slice(rest);
                return Some(code_points);
            }
            return None;
        }
        let Expr::App(app3) = current else {
            return None;
        };

        if let Expr::Const(nil) = &*app3.f {
            if nil.name == "List.nil" && is_unicode_code_point_const(&app3.arg) {
                return Some(code_points);
            }
            return None;
        }

        let Expr::App(app2) = &*app3.f else {
            return None;
        };
        let Expr::App(app1) = &*app2.f else {
            return None;
        };
        let Expr::Const(cons) = &*app1.f else {
            return None;
        };
        if cons.name != "List.cons" || !is_unicode_code_point_const(&app1.arg) {
            return None;
        }

        // Head: UnicodeCodePoint.mk <code> <proof>
        let Expr::App(mk_app2) = &*app2.arg else {
            return None;
        };
        let Expr::App(mk_app1) = &*mk_app2.f else {
            return None;
        };
        let Expr::Const(mk) = &*mk_app1.f else {
            return None;
        };
        if mk.name != "UnicodeCodePoint.mk" {
            return None;
        }
        let code = u32::try_from(nat_value(&mk_app1.arg)?).ok()?;
        if code > UNICODE_CODE_POINT_MAX {
            return None;
        }
        code_points.push(code);
        current = &app3.arg;
    }
}

#[pymethods]
impl ESort {
    fn __str__(&self) -> String {
        Expr::Sort(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl EFVar {
    fn __str__(&self) -> String {
        Expr::FVar(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl EBVar {
    fn __str__(&self) -> String {
        Expr::BVar(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl EConst {
    fn __str__(&self) -> String {
        Expr::Const(self.clone()).to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

// ---------------------------------------------------------------------------
// Iterative Drop — prevents stack overflow on deeply nested expression trees
// ---------------------------------------------------------------------------

impl Drop for Expr {
    fn drop(&mut self) {
        fn push_children(expr: &mut Expr, stack: &mut Vec<Expr>) {
            match expr {
                Expr::App(app) => {
                    if let Some(inner_app) = Arc::get_mut(app) {
                        if let Some(inner) = Arc::get_mut(&mut inner_app.f) {
                            // Replace the child with a trivial sentinel (Expr::bvar(0))
                            // before pushing so the original Arc drops without recursion.
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                        if let Some(inner) = Arc::get_mut(&mut inner_app.arg) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                    }
                }
                Expr::Lam(lam) => {
                    if let Some(inner_lam) = Arc::get_mut(lam) {
                        if let Some(inner) = Arc::get_mut(&mut inner_lam.t) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                        if let Some(inner) = Arc::get_mut(&mut inner_lam.body) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                    }
                }
                Expr::Pi(pi) => {
                    if let Some(inner_pi) = Arc::get_mut(pi) {
                        if let Some(inner) = Arc::get_mut(&mut inner_pi.t) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                        if let Some(inner) = Arc::get_mut(&mut inner_pi.body) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                    }
                }
                Expr::Let(let_expr) => {
                    if let Some(inner_let) = Arc::get_mut(let_expr) {
                        if let Some(inner) = Arc::get_mut(&mut inner_let.t) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                        if let Some(inner) = Arc::get_mut(&mut inner_let.value) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                        if let Some(inner) = Arc::get_mut(&mut inner_let.body) {
                            stack.push(std::mem::replace(inner, Expr::bvar(0)));
                        }
                    }
                }
                Expr::Lit(el) => {
                    let _ = el;
                }
                Expr::Sort(_) | Expr::FVar(_) | Expr::BVar(_) | Expr::Const(_) | Expr::MVar(_) => {}
            }
        }

        let mut stack = Vec::new();
        push_children(self, &mut stack);
        while let Some(mut node) = stack.pop() {
            push_children(&mut node, &mut stack);
        }
    }
}

impl<'py> IntoPyObject<'py> for Expr {
    type Target = PyAny;
    type Output = Bound<'py, Self::Target>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        match self {
            Expr::Sort(ref s) => s.clone().into_pyobject(py).map(Bound::into_any),
            Expr::FVar(ref v) => v.clone().into_pyobject(py).map(Bound::into_any),
            Expr::BVar(ref b) => b.clone().into_pyobject(py).map(Bound::into_any),
            Expr::Const(ref c) => c.clone().into_pyobject(py).map(Bound::into_any),
            Expr::App(ref a) => (**a).clone().into_pyobject(py).map(Bound::into_any),
            Expr::Lam(ref l) => (**l).clone().into_pyobject(py).map(Bound::into_any),
            Expr::Pi(ref p) => (**p).clone().into_pyobject(py).map(Bound::into_any),
            Expr::Let(ref l) => (**l).clone().into_pyobject(py).map(Bound::into_any),
            Expr::Lit(ref l) => l.clone().into_pyobject(py).map(Bound::into_any),
            Expr::MVar(ref m) => m.clone().into_pyobject(py).map(Bound::into_any),
        }
    }
}

#[derive(FromPyObject)]
enum PyExprRef<'py> {
    Sort(PyRef<'py, ESort>),
    FVar(PyRef<'py, EFVar>),
    BVar(PyRef<'py, EBVar>),
    Const(PyRef<'py, EConst>),
    App(PyRef<'py, EApp>),
    Lam(PyRef<'py, ELam>),
    Pi(PyRef<'py, EPi>),
    Let(PyRef<'py, ELet>),
    Lit(PyRef<'py, ELit>),
    MVar(PyRef<'py, EMVar>),
}

impl<'a, 'py> FromPyObject<'a, 'py> for Expr {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        match ob.extract::<PyExprRef<'py>>()? {
            PyExprRef::Sort(s) => Ok(Expr::Sort(s.clone())),
            PyExprRef::FVar(v) => Ok(Expr::FVar(v.clone())),
            PyExprRef::BVar(b) => Ok(Expr::BVar(b.clone())),
            PyExprRef::Const(c) => Ok(Expr::Const(c.clone())),
            PyExprRef::App(a) => Ok(Expr::App(Arc::new((*a).clone()))),
            PyExprRef::Lam(l) => Ok(Expr::Lam(Arc::new((*l).clone()))),
            PyExprRef::Pi(p) => Ok(Expr::Pi(Arc::new((*p).clone()))),
            PyExprRef::Let(l) => Ok(Expr::Let(Arc::new((*l).clone()))),
            PyExprRef::Lit(l) => Ok(Expr::Lit(l.clone())),
            PyExprRef::MVar(m) => Ok(Expr::MVar(m.clone())),
        }
    }
}

pub(crate) fn to_py_data<'py>(py: Python<'py>, expr: &Expr) -> PyResult<Py<PyAny>> {
    let fields: Vec<Py<PyAny>> = match expr {
        Expr::Sort(sort) => vec![
            "sort".into_pyobject(py)?.unbind().into_any(),
            univ_level::to_py_data(py, &sort.level)?,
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
                .map(|level| univ_level::to_py_data(py, level))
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
                (*value).into_pyobject(py)?.unbind().into_any(),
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
        "sort" if fields.len() == 2 => {
            Ok(Expr::sort(univ_level::from_py_data(fields[1].bind(py))?))
        }
        "fvar" if fields.len() == 2 => Ok(Expr::fvar(text(1)?)),
        "bvar" if fields.len() == 2 => Ok(Expr::bvar(fields[1].bind(py).extract()?)),
        "const" if fields.len() == 3 => {
            let levels = fields[2]
                .bind(py)
                .extract::<Vec<Py<PyAny>>>()?
                .iter()
                .map(|level| univ_level::from_py_data(level.bind(py)))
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
        "lit_nat" if fields.len() == 2 => {
            Ok(Expr::lit(Literal::Nat(fields[1].bind(py).extract()?)))
        }
        "lit_string" if fields.len() == 2 => {
            // Current format: tuple of code points. Accept the legacy
            // plain-string payload as well.
            if let Ok(code_points) = fields[1].bind(py).extract::<Vec<u32>>() {
                Literal::string(code_points).map(Expr::lit).ok_or_else(|| {
                    PyValueError::new_err("Invalid Unicode code point in string literal data")
                })
            } else {
                Ok(Expr::lit(fields[1].bind(py).extract::<Literal>()?))
            }
        }
        "mvar" if fields.len() == 2 => Ok(Expr::mvar(text(1)?)),
        _ => Err(PyTypeError::new_err("Invalid expression data")),
    }
}

#[pyfunction(name = "_expr_to_data")]
fn py_expr_to_data(py: Python<'_>, expr: Expr) -> PyResult<Py<PyAny>> {
    to_py_data(py, &expr)
}

#[pyfunction(name = "_expr_from_data")]
fn py_expr_from_data(data: &Bound<'_, PyAny>) -> PyResult<Expr> {
    from_py_data(data)
}

pub static SORT_PROP: LazyLock<ESort> = LazyLock::new(|| ESort {
    level: univ_level::UnivLevel::Zero(univ_level::UnivLevelZero),
});

pub static SORT_TYPE: LazyLock<ESort> = LazyLock::new(|| ESort {
    level: univ_level::UnivLevel::Succ(Arc::new(univ_level::UnivLevelSucc {
        pred: Arc::new(univ_level::UnivLevel::Zero(univ_level::UnivLevelZero)),
    })),
});

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ESort>()?;
    m.add_class::<EFVar>()?;
    m.add_class::<EBVar>()?;
    m.add_class::<EConst>()?;
    m.add_class::<EApp>()?;
    m.add_class::<ELam>()?;
    m.add_class::<EPi>()?;
    m.add_class::<ELet>()?;
    m.add_class::<ELit>()?;
    m.add_class::<EMVar>()?;
    m.add_function(wrap_pyfunction!(py_expr_to_data, m)?)?;
    m.add_function(wrap_pyfunction!(py_expr_from_data, m)?)?;
    m.add("SORT_PROP", SORT_PROP.clone())?;
    m.add("SORT_TYPE", SORT_TYPE.clone())?;
    Ok(())
}
