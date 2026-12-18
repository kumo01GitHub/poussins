//! Pure iterative expression and universe level operations with Copy-on-Write sharing.
//!
//! Internal Rust functions operate directly on borrowed `&Expr` / `&UnivLevel` references
//! without Python/PyO3 overhead so kernel, elaborator, and builder modules can share them.
//! Python-exposed `#[pyfunction]` wrappers live in a dedicated section at the bottom and
//! are registered via [`register`].

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PySet};

use crate::ast::expr::{EApp, EBVar, EFVar, ELam, ELet, EPi, Expr};
use crate::ast::univ_level::UnivLevel;
use crate::builders::expr::ExprInput;
use crate::builders::univ_level::{UnivLevelInput, try_build_univ_level};

// ---------------------------------------------------------------------------
// Common iterative traversal framework with Copy-on-Write (Maximal Sharing)
// ---------------------------------------------------------------------------

/// Unwrap a single-owner `Arc`, or clone the inner value if shared.
#[inline]
fn arc_unwrap_or_clone<T: Clone>(arc: Arc<T>) -> T {
    Arc::try_unwrap(arc).unwrap_or_else(|a| (*a).clone())
}

/// Pre-order node transform function receiving `(current_expr, binder_depth)`.
///
/// Returning `Some(replacement)` short-circuits traversal of `current_expr`'s children
/// and emits `replacement` directly; returning `None` continues descending into children
/// (or clones leaf nodes as-is).
type NodeFn<'a> = &'a dyn Fn(&Expr, usize) -> Option<Expr>;

/// Generic iterative expression traversal with Copy-on-Write sharing.
///
/// Walks the AST with an explicit task/result stack (stack-safe for deeply
/// nested terms). `node_fn` is checked before descending into children, allowing
/// both leaf transforms (`shift`, `bind`, `instantiate_bvar`) and whole-subtree
/// replacements (`subst_expr`) to share the same iterative engine.
fn traverse(expr: &Expr, initial_depth: usize, node_fn: NodeFn<'_>) -> Expr {
    enum Task<'a> {
        Visit(&'a Expr, usize),
        ReconstructApp(&'a Arc<EApp>),
        ReconstructLam(&'a Arc<ELam>),
        ReconstructPi(&'a Arc<EPi>),
        ReconstructLet(&'a Arc<ELet>),
    }

    let mut tasks = vec![Task::Visit(expr, initial_depth)];
    let mut results: Vec<Arc<Expr>> = Vec::new();

    while let Some(task) = tasks.pop() {
        match task {
            Task::Visit(cur, depth) => {
                if let Some(replaced) = node_fn(cur, depth) {
                    results.push(Arc::new(replaced));
                    continue;
                }
                match cur {
                    Expr::App(app) => {
                        tasks.push(Task::ReconstructApp(app));
                        tasks.push(Task::Visit(&app.arg, depth));
                        tasks.push(Task::Visit(&app.f, depth));
                    }
                    Expr::Lam(lam) => {
                        tasks.push(Task::ReconstructLam(lam));
                        tasks.push(Task::Visit(&lam.body, depth + 1));
                        tasks.push(Task::Visit(&lam.t, depth));
                    }
                    Expr::Pi(pi) => {
                        tasks.push(Task::ReconstructPi(pi));
                        tasks.push(Task::Visit(&pi.body, depth + 1));
                        tasks.push(Task::Visit(&pi.t, depth));
                    }
                    Expr::Let(let_expr) => {
                        tasks.push(Task::ReconstructLet(let_expr));
                        tasks.push(Task::Visit(&let_expr.body, depth + 1));
                        tasks.push(Task::Visit(&let_expr.value, depth));
                        tasks.push(Task::Visit(&let_expr.t, depth));
                    }
                    leaf => {
                        results.push(Arc::new(leaf.clone()));
                    }
                }
            }
            Task::ReconstructApp(orig) => {
                let arg = results.pop().unwrap();
                let fn_expr = results.pop().unwrap();
                if (Arc::ptr_eq(&orig.f, &fn_expr) || *orig.f == *fn_expr)
                    && (Arc::ptr_eq(&orig.arg, &arg) || *orig.arg == *arg)
                {
                    results.push(Arc::new(Expr::App(Arc::clone(orig))));
                } else {
                    results.push(Arc::new(Expr::app(fn_expr, arg)));
                }
            }
            Task::ReconstructLam(orig) => {
                let body = results.pop().unwrap();
                let domain = results.pop().unwrap();
                if (Arc::ptr_eq(&orig.t, &domain) || *orig.t == *domain)
                    && (Arc::ptr_eq(&orig.body, &body) || *orig.body == *body)
                {
                    results.push(Arc::new(Expr::Lam(Arc::clone(orig))));
                } else {
                    results.push(Arc::new(Expr::lam(orig.var.clone(), domain, body)));
                }
            }
            Task::ReconstructPi(orig) => {
                let body = results.pop().unwrap();
                let domain = results.pop().unwrap();
                if (Arc::ptr_eq(&orig.t, &domain) || *orig.t == *domain)
                    && (Arc::ptr_eq(&orig.body, &body) || *orig.body == *body)
                {
                    results.push(Arc::new(Expr::Pi(Arc::clone(orig))));
                } else {
                    results.push(Arc::new(Expr::pi(orig.var.clone(), domain, body)));
                }
            }
            Task::ReconstructLet(orig) => {
                let body = results.pop().unwrap();
                let value = results.pop().unwrap();
                let var_type = results.pop().unwrap();
                if (Arc::ptr_eq(&orig.t, &var_type) || *orig.t == *var_type)
                    && (Arc::ptr_eq(&orig.value, &value) || *orig.value == *value)
                    && (Arc::ptr_eq(&orig.body, &body) || *orig.body == *body)
                {
                    results.push(Arc::new(Expr::Let(Arc::clone(orig))));
                } else {
                    results.push(Arc::new(Expr::let_(
                        orig.var.clone(),
                        var_type,
                        value,
                        body,
                    )));
                }
            }
        }
    }

    let root = results.pop().unwrap();
    arc_unwrap_or_clone(root)
}

/// Helper to shift `replacement` by `depth` only when it contains loose bound variables.
#[inline]
fn shift_for_depth(replacement: &Expr, depth: usize) -> Expr {
    if depth > 0 && replacement.loose_bvar_range() > 0 {
        shift(replacement, depth as isize, 0)
    } else {
        replacement.clone()
    }
}

// ---------------------------------------------------------------------------
// Iterative universe level instantiation
// ---------------------------------------------------------------------------

/// Instantiate universe level parameters `params` with `args` in `level` iteratively.
fn instantiate_params(level: &UnivLevel, params: &[String], args: &[UnivLevel]) -> UnivLevel {
    enum LevelTask<'a> {
        Visit(&'a UnivLevel),
        BuildSucc(&'a UnivLevel),
        BuildMax(&'a UnivLevel),
        BuildIMax(&'a UnivLevel),
    }

    let mut tasks = vec![LevelTask::Visit(level)];
    let mut results: Vec<UnivLevel> = Vec::new();

    while let Some(task) = tasks.pop() {
        match task {
            LevelTask::Visit(cur) => match cur {
                UnivLevel::Zero(_) => results.push(cur.clone()),
                UnivLevel::Param(p) => {
                    if let Some(pos) = params.iter().position(|name| name == &p.name) {
                        results.push(args[pos].clone());
                    } else {
                        results.push(cur.clone());
                    }
                }
                UnivLevel::Succ(s) => {
                    tasks.push(LevelTask::BuildSucc(cur));
                    tasks.push(LevelTask::Visit(&s.pred));
                }
                UnivLevel::Max(m) => {
                    tasks.push(LevelTask::BuildMax(cur));
                    tasks.push(LevelTask::Visit(&m.right));
                    tasks.push(LevelTask::Visit(&m.left));
                }
                UnivLevel::IMax(im) => {
                    tasks.push(LevelTask::BuildIMax(cur));
                    tasks.push(LevelTask::Visit(&im.right));
                    tasks.push(LevelTask::Visit(&im.left));
                }
            },
            LevelTask::BuildSucc(orig) => {
                let pred = results.pop().unwrap();
                if let UnivLevel::Succ(s) = orig {
                    if pred == *s.pred {
                        results.push(orig.clone());
                        continue;
                    }
                }
                results.push(UnivLevel::succ(Arc::new(pred)));
            }
            LevelTask::BuildMax(orig) => {
                let right = results.pop().unwrap();
                let left = results.pop().unwrap();
                if let UnivLevel::Max(m) = orig {
                    if left == *m.left && right == *m.right {
                        results.push(orig.clone());
                        continue;
                    }
                }
                results.push(UnivLevel::max(Arc::new(left), Arc::new(right)));
            }
            LevelTask::BuildIMax(orig) => {
                let right = results.pop().unwrap();
                let left = results.pop().unwrap();
                if let UnivLevel::IMax(im) = orig {
                    if left == *im.left && right == *im.right {
                        results.push(orig.clone());
                        continue;
                    }
                }
                results.push(UnivLevel::imax(Arc::new(left), Arc::new(right)));
            }
        }
    }

    results.pop().unwrap()
}

// ---------------------------------------------------------------------------
// Core Rust operations (pure, reference-based, zero PyO3 overhead)
// ---------------------------------------------------------------------------

/// Shift de Bruijn indices >= `cutoff` by `delta` (supports positive and negative offsets).
pub fn shift(expr: &Expr, delta: isize, cutoff: usize) -> Expr {
    if delta == 0 || expr.loose_bvar_range() <= cutoff {
        return expr.clone();
    }
    traverse(expr, cutoff, &|cur, cur_cutoff| match cur {
        Expr::BVar(EBVar { idx }) if *idx >= cur_cutoff => {
            let shifted = idx.checked_add_signed(delta).unwrap_or_else(|| {
                panic!("de Bruijn index underflow during shift: idx={idx}, delta={delta}")
            });
            Some(Expr::bvar(shifted))
        }
        _ => None,
    })
}

/// Instantiate `BVar(0)` with `replacement` in `expr`, shifting `replacement`
/// appropriately under binders and decrementing outer bound variables (`idx > 0`) by 1.
pub fn instantiate_bvar(expr: &Expr, replacement: &Expr) -> Expr {
    if expr.loose_bvar_range() == 0 {
        return expr.clone();
    }
    traverse(expr, 0, &|cur, cur_target| match cur {
        Expr::BVar(EBVar { idx }) => {
            if *idx == cur_target {
                Some(shift_for_depth(replacement, cur_target))
            } else if *idx > cur_target {
                Some(Expr::bvar(idx - 1))
            } else {
                None
            }
        }
        _ => None,
    })
}

/// Instantiate universe level parameters `params` with `args` in `expr` iteratively.
pub fn instantiate_univ_level(expr: &Expr, params: &[String], args: &[UnivLevel]) -> Expr {
    if params.is_empty() || params.len() != args.len() {
        return expr.clone();
    }
    traverse(expr, 0, &|cur, _depth| match cur {
        Expr::Sort(s) => {
            let new_lvl = instantiate_params(&s.level, params, args);
            if new_lvl == s.level {
                None
            } else {
                Some(Expr::sort(new_lvl))
            }
        }
        Expr::Const(c) => {
            if c.levels.is_empty() {
                return None;
            }
            let mut changed = false;
            let mut new_levels = Vec::with_capacity(c.levels.len());
            for lvl in &c.levels {
                let inst = instantiate_params(lvl, params, args);
                if inst != *lvl {
                    changed = true;
                }
                new_levels.push(inst);
            }
            if changed {
                Some(Expr::const_(c.name.clone(), new_levels))
            } else {
                None
            }
        }
        _ => None,
    })
}

/// Bind a free variable `name` to a de Bruijn index iteratively (stack-safe).
pub fn bind(expr: &Expr, name: &str) -> Expr {
    traverse(expr, 0, &|cur, depth| match cur {
        Expr::FVar(EFVar { name: n }) if n == name => Some(Expr::bvar(depth)),
        _ => None,
    })
}

/// Substitute structurally matching occurrences of `old` in `expr` with `new`,
/// shifting loose bound variables of `new` by binder depth when replaced under binders.
pub fn subst_expr(expr: &Expr, old: &Expr, new: &Expr) -> Expr {
    if old == new {
        return expr.clone();
    }
    traverse(expr, 0, &|cur, depth| {
        if cur == old {
            Some(shift_for_depth(new, depth))
        } else {
            None
        }
    })
}

/// Simultaneously substitute `(fvar_name, replacement)` pairs in `expr` in a single pass.
pub(crate) fn subst_fvars(expr: &Expr, subst: &[(String, Expr)]) -> Expr {
    if subst.is_empty() {
        return expr.clone();
    }
    let map: HashMap<&str, &Expr> = subst.iter().map(|(k, v)| (k.as_str(), v)).collect();
    traverse(expr, 0, &|cur, depth| match cur {
        Expr::FVar(EFVar { name }) => map
            .get(name.as_str())
            .map(|repl| shift_for_depth(repl, depth)),
        _ => None,
    })
}

// ---------------------------------------------------------------------------
// Variable / Metavariable / Universe parameter inspection helpers
// ---------------------------------------------------------------------------

/// Push unique universe level parameter (`UnivLevel::Param`) names occurring in
/// `level` into `ordered` and `seen` in left-to-right pre-order.
fn push_level_params(level: &UnivLevel, ordered: &mut Vec<String>, seen: &mut HashSet<String>) {
    let mut stack = vec![level];
    while let Some(cur) = stack.pop() {
        match cur {
            UnivLevel::Zero(_) => {}
            UnivLevel::Param(p) => {
                if seen.insert(p.name.clone()) {
                    ordered.push(p.name.clone());
                }
            }
            UnivLevel::Succ(s) => stack.push(&s.pred),
            UnivLevel::Max(m) => {
                stack.push(&m.right);
                stack.push(&m.left);
            }
            UnivLevel::IMax(im) => {
                stack.push(&im.right);
                stack.push(&im.left);
            }
        }
    }
}

/// Collect unique universe level parameter names occurring in `level`.
pub fn collect_univ_level_params_from_level(level: &UnivLevel, initial: &[String]) -> Vec<String> {
    let mut ordered: Vec<String> = initial.to_vec();
    let mut seen: HashSet<String> = initial.iter().cloned().collect();
    push_level_params(level, &mut ordered, &mut seen);
    ordered
}

/// Collect unique universe level parameter names occurring in `expr`, extending `initial`.
pub fn collect_univ_level_params_into(expr: &Expr, initial: &[String]) -> Vec<String> {
    let mut ordered: Vec<String> = initial.to_vec();
    let mut seen: HashSet<String> = initial.iter().cloned().collect();
    walk_expr(expr, &mut |cur| match cur {
        Expr::Sort(s) => {
            push_level_params(&s.level, &mut ordered, &mut seen);
            true
        }
        Expr::Const(c) => {
            for lvl in &c.levels {
                push_level_params(lvl, &mut ordered, &mut seen);
            }
            true
        }
        _ => true,
    });
    ordered
}

/// Collect unique universe level parameter names occurring in `expr`.
pub fn collect_univ_level_params(expr: &Expr) -> Vec<String> {
    collect_univ_level_params_into(expr, &[])
}

/// Pre-order iterative AST visitor supporting early termination when `visit` returns `false`.
fn walk_expr<'a>(expr: &'a Expr, visit: &mut dyn FnMut(&'a Expr) -> bool) {
    let mut stack = vec![expr];
    while let Some(cur) = stack.pop() {
        if !visit(cur) {
            return;
        }
        match cur {
            Expr::App(app) => {
                stack.push(&app.arg);
                stack.push(&app.f);
            }
            Expr::Lam(lam) => {
                stack.push(&lam.body);
                stack.push(&lam.t);
            }
            Expr::Pi(pi) => {
                stack.push(&pi.body);
                stack.push(&pi.t);
            }
            Expr::Let(let_expr) => {
                stack.push(&let_expr.body);
                stack.push(&let_expr.value);
                stack.push(&let_expr.t);
            }
            Expr::BVar(_)
            | Expr::FVar(_)
            | Expr::Sort(_)
            | Expr::Const(_)
            | Expr::MVar(_)
            | Expr::Lit(_) => {}
        }
    }
}

/// Collect all free variable (`Expr::FVar`) names occurring in `expr`.
pub(crate) fn collect_fvar_names(expr: &Expr) -> HashSet<String> {
    let mut names = HashSet::new();
    walk_expr(expr, &mut |cur| {
        if let Expr::FVar(v) = cur {
            names.insert(v.name.clone());
        }
        true
    });
    names
}

/// Collect unique metavariable (`Expr::MVar`) IDs occurring in `expr` in left-to-right pre-order.
pub(crate) fn collect_mvar_ids(expr: &Expr) -> Vec<String> {
    let mut ordered = Vec::new();
    let mut seen = HashSet::new();
    walk_expr(expr, &mut |cur| {
        if let Expr::MVar(m) = cur {
            if seen.insert(m.id.clone()) {
                ordered.push(m.id.clone());
            }
        }
        true
    });
    ordered
}

/// Check iteratively whether a constant named `const_name` occurs anywhere in `expr`.
pub(crate) fn occurs_in_const(const_name: &str, expr: &Expr) -> bool {
    let mut found = false;
    walk_expr(expr, &mut |cur| {
        if let Expr::Const(c) = cur {
            if c.name == const_name {
                found = true;
                return false;
            }
        }
        true
    });
    found
}

/// Check iteratively whether a free variable named `fvar_name` occurs anywhere in `expr`.
pub(crate) fn occurs_in_fvar(fvar_name: &str, expr: &Expr) -> bool {
    let mut found = false;
    walk_expr(expr, &mut |cur| {
        if let Expr::FVar(v) = cur {
            if v.name == fvar_name {
                found = true;
                return false;
            }
        }
        true
    });
    found
}

// ---------------------------------------------------------------------------
// Structural AST decomposition & telescope helpers
// ---------------------------------------------------------------------------

/// Decompose a curried application `f a_1 a_2 ... a_n` into `(f, vec![a_1, a_2, ..., a_n])`.
pub(crate) fn decompose_app(expr: &Expr) -> (&Expr, Vec<&Expr>) {
    let mut args = Vec::new();
    let mut cur = expr;
    while let Expr::App(app) = cur {
        args.push(app.arg.as_ref());
        cur = app.f.as_ref();
    }
    args.reverse();
    (cur, args)
}

/// Decompose leading `Expr::Pi` binders (up to `max_binders` if specified) into
/// `(vec![(var_name, domain_type), ...], body)`.
///
/// Note: `body` (and later domain types) still retain their de Bruijn indices relative
/// to the stripped binders; callers instantiating them should use `instantiate_bvar`.
pub(crate) fn decompose_pi(expr: &Expr, max_binders: Option<usize>) -> (Vec<(&str, &Expr)>, &Expr) {
    let limit = max_binders.unwrap_or(usize::MAX);
    let mut binders = Vec::new();
    let mut cur = expr;
    while binders.len() < limit {
        match cur {
            Expr::Pi(pi) => {
                binders.push((pi.var.as_str(), pi.t.as_ref()));
                cur = pi.body.as_ref();
            }
            _ => break,
        }
    }
    (binders, cur)
}

/// Fold `head` with `args` into left-associative applications `((head a_1) a_2) ...`.
pub(crate) fn build_app(mut head: Expr, args: impl IntoIterator<Item = Expr>) -> Expr {
    for arg in args {
        head = Expr::app(Arc::new(head), Arc::new(arg));
    }
    head
}

/// Wrap `body` in nested `Expr::Pi` binders from `binders`, abstracting each free variable
/// name (except `"_"` wildcards) into a bound de Bruijn variable.
pub(crate) fn abstract_pi_telescope(binders: &[(String, Expr)], mut body: Expr) -> Expr {
    for (name, dom) in binders.iter().rev() {
        let bound_body = if name == "_" { body } else { bind(&body, name) };
        body = Expr::pi(name.clone(), Arc::new(dom.clone()), Arc::new(bound_body));
    }
    body
}

/// Wrap `body` in nested `Expr::Lam` binders from `binders`, abstracting each free variable
/// name (except `"_"` wildcards) into a bound de Bruijn variable.
pub(crate) fn abstract_lam_telescope(binders: &[(String, Expr)], mut body: Expr) -> Expr {
    for (name, dom) in binders.iter().rev() {
        let bound_body = if name == "_" { body } else { bind(&body, name) };
        body = Expr::lam(name.clone(), Arc::new(dom.clone()), Arc::new(bound_body));
    }
    body
}

// ---------------------------------------------------------------------------
// Python bindings (thin boundary wrappers over pure Rust operations)
// ---------------------------------------------------------------------------

#[pyfunction]
#[pyo3(name = "decompose_app")]
fn py_decompose_app(expr: Expr) -> (Expr, Vec<Expr>) {
    let (head, args) = decompose_app(&expr);
    (head.clone(), args.into_iter().cloned().collect())
}

#[pyfunction]
#[pyo3(name = "decompose_pi", signature = (expr, max_binders = None))]
fn py_decompose_pi(expr: Expr, max_binders: Option<usize>) -> (Vec<(String, Expr)>, Expr) {
    let (binders, body) = decompose_pi(&expr, max_binders);
    let owned_binders = binders
        .into_iter()
        .map(|(name, ty)| (name.to_owned(), ty.clone()))
        .collect();
    (owned_binders, body.clone())
}

#[pyfunction]
#[pyo3(name = "instantiate_bvar")]
fn py_instantiate_bvar(expr: Expr, replacement: ExprInput) -> Expr {
    instantiate_bvar(&expr, &replacement.0)
}

#[pyfunction]
#[pyo3(name = "bind")]
fn py_bind(expr: Expr, name: String) -> Expr {
    bind(&expr, &name)
}

#[pyfunction]
#[pyo3(name = "shift", signature = (expr, delta, cutoff = 0))]
fn py_shift(expr: Expr, delta: isize, cutoff: usize) -> Expr {
    shift(&expr, delta, cutoff)
}

#[pyfunction]
#[pyo3(name = "subst_expr")]
fn py_subst_expr(expr: Expr, old: ExprInput, new: ExprInput) -> Expr {
    subst_expr(&expr, &old.0, &new.0)
}

#[pyfunction]
#[pyo3(name = "subst_fvars")]
fn py_subst_fvars(expr: Expr, subst: &Bound<'_, PyAny>) -> PyResult<Expr> {
    let pairs: Vec<(String, Expr)> = if let Ok(dict) = subst.cast::<PyDict>() {
        let mut out = Vec::with_capacity(dict.len());
        for (k, v) in dict.iter() {
            let name: String = k.extract()?;
            let repl: ExprInput = v.extract()?;
            out.push((name, repl.0));
        }
        out
    } else {
        let mut out = Vec::new();
        for item in subst.try_iter()? {
            let (name, repl): (String, ExprInput) = item?.extract()?;
            out.push((name, repl.0));
        }
        out
    };
    Ok(subst_fvars(&expr, &pairs))
}

#[pyfunction]
#[pyo3(name = "instantiate_univ_level")]
fn py_instantiate_univ_level(
    expr: Expr,
    params: Vec<String>,
    args: Vec<UnivLevelInput>,
) -> PyResult<Expr> {
    if params.len() != args.len() {
        return Err(PyValueError::new_err(format!(
            "params length ({}) must match args length ({})",
            params.len(),
            args.len()
        )));
    }
    let resolved_args: Vec<UnivLevel> = args
        .into_iter()
        .map(try_build_univ_level)
        .collect::<PyResult<Vec<_>>>()?;
    Ok(instantiate_univ_level(&expr, &params, &resolved_args))
}

#[pyfunction]
#[pyo3(name = "collect_fvar_names")]
fn py_collect_fvar_names<'py>(py: Python<'py>, expr: Expr) -> PyResult<Bound<'py, PySet>> {
    PySet::new(py, collect_fvar_names(&expr))
}

#[pyfunction]
#[pyo3(name = "collect_mvar_ids")]
fn py_collect_mvar_ids(expr: Expr) -> Vec<String> {
    collect_mvar_ids(&expr)
}

#[pyfunction]
#[pyo3(name = "occurs_in_fvar")]
fn py_occurs_in_fvar(name: String, expr: Expr) -> bool {
    occurs_in_fvar(&name, &expr)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(py_decompose_app, m)?)?;
    m.add_function(wrap_pyfunction!(py_decompose_pi, m)?)?;
    m.add_function(wrap_pyfunction!(py_instantiate_bvar, m)?)?;
    m.add_function(wrap_pyfunction!(py_bind, m)?)?;
    m.add_function(wrap_pyfunction!(py_shift, m)?)?;
    m.add_function(wrap_pyfunction!(py_subst_expr, m)?)?;
    m.add_function(wrap_pyfunction!(py_subst_fvars, m)?)?;
    m.add_function(wrap_pyfunction!(py_instantiate_univ_level, m)?)?;
    m.add_function(wrap_pyfunction!(py_collect_fvar_names, m)?)?;
    m.add_function(wrap_pyfunction!(py_collect_mvar_ids, m)?)?;
    m.add_function(wrap_pyfunction!(py_occurs_in_fvar, m)?)?;
    Ok(())
}
