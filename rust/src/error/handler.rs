//! PyO3 exception definitions and boundary handler for `_core` errors.
//!
//! # Architecture & Boundary Rules
//! - **Self-Contained Exception Hierarchy**:
//!
//!   ```text
//!   Exception
//!       -- CoreError
//!             |-- KernelError
//!             |     |-- KernelTypeError
//!             |     |-- KernelStateError
//!             |     -- KernelValueError
//!             |-- ElaborationError
//!             |     |-- ElaborationStateError
//!             |     `-- ElaborationValueError
//!             -- BuilderError
//!   ```
//! - **Boundary Only**: This module is the ONLY place where domain errors are translated
//!   into Python exceptions (`PyErr`), human-readable messages, and machine-readable error
//!   codes. Core Rust modules must never import this module directly.

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyRuntimeError};
use pyo3::prelude::*;

use crate::error::domain::{
    BuilderError as DomainBuilderError, ElaborationError as DomainElaborationError, ErrorCategory,
    KernelError as DomainKernelError, StateError,
};

create_exception!(
    poussins._core,
    CoreError,
    PyException,
    "Base exception for errors originating from the Rust `_core` engine."
);
create_exception!(
    poussins._core,
    KernelError,
    CoreError,
    "Base exception for kernel type checking, state, and value validation errors."
);
create_exception!(
    poussins._core,
    KernelTypeError,
    KernelError,
    "Raised when kernel type checking, definitional equality, universe, or unification fails."
);
create_exception!(
    poussins._core,
    KernelStateError,
    KernelError,
    "Raised when goal, metavariable, local context, or proof-manager state checks fail."
);
create_exception!(
    poussins._core,
    KernelValueError,
    KernelError,
    "Raised when variable, constant, universe arity, or value validation fails."
);
create_exception!(
    poussins._core,
    ElaborationError,
    CoreError,
    "Base exception for elaboration-layer errors outside the kernel."
);
create_exception!(
    poussins._core,
    ElaborationStateError,
    ElaborationError,
    "Raised when proof-session transaction or proof-manager state operations fail."
);
create_exception!(
    poussins._core,
    ElaborationValueError,
    ElaborationError,
    "Raised when a value supplied to the elaborator is invalid: metavariables where none may appear, subgoal mismatch, out-of-scope free variables, or a type mismatch judged by unification."
);
create_exception!(
    poussins._core,
    BuilderError,
    CoreError,
    "Raised when AST, environment, or declaration spec construction fails in `_core`."
);

/// Register `CoreError` and all its subclasses onto the `poussins._core` Python module.
pub fn register_exceptions(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("CoreError", py.get_type::<CoreError>())?;
    m.add("KernelError", py.get_type::<KernelError>())?;
    m.add("KernelTypeError", py.get_type::<KernelTypeError>())?;
    m.add("KernelStateError", py.get_type::<KernelStateError>())?;
    m.add("KernelValueError", py.get_type::<KernelValueError>())?;
    m.add("ElaborationError", py.get_type::<ElaborationError>())?;
    m.add(
        "ElaborationStateError",
        py.get_type::<ElaborationStateError>(),
    )?;
    m.add(
        "ElaborationValueError",
        py.get_type::<ElaborationValueError>(),
    )?;
    m.add("BuilderError", py.get_type::<BuilderError>())?;
    Ok(())
}

impl From<DomainKernelError> for PyErr {
    fn from(err: DomainKernelError) -> PyErr {
        Python::attach(|py| build_py_err(py, err))
    }
}

fn build_py_err(py: Python<'_>, err: DomainKernelError) -> PyErr {
    let message = format_message(&err);
    let cls = match err.category() {
        ErrorCategory::KernelTypeError => py.get_type::<KernelTypeError>(),
        ErrorCategory::KernelStateError => py.get_type::<KernelStateError>(),
        ErrorCategory::KernelValueError => py.get_type::<KernelValueError>(),
        ErrorCategory::ElaborationError => py.get_type::<ElaborationError>(),
        ErrorCategory::ElaborationStateError => py.get_type::<ElaborationStateError>(),
        ErrorCategory::ElaborationValueError => py.get_type::<ElaborationValueError>(),
        ErrorCategory::BuilderError => py.get_type::<BuilderError>(),
    };

    let Ok(exc_inst) = cls.call1((message.clone(),)) else {
        return PyRuntimeError::new_err(message);
    };

    let _ = exc_inst.setattr("code", error_code(&err));
    attach_structured_fields(&exc_inst, &err);
    PyErr::from_value(exc_inst)
}

fn error_code(err: &DomainKernelError) -> &'static str {
    match err {
        DomainKernelError::TypeMismatch(_) => "type_mismatch",
        DomainKernelError::DefEqMismatch { .. } => "def_eq_mismatch",
        DomainKernelError::NotAPi { .. } => "not_a_pi",
        DomainKernelError::NotASort { .. } => "not_a_sort",
        DomainKernelError::UniverseMismatch { .. } => "universe_mismatch",
        DomainKernelError::UnificationFailed { .. } => "unification_failed",
        DomainKernelError::OccursCheckFailed { .. } => "occurs_check_failed",
        DomainKernelError::MVarNotFound { .. } => "mvar_not_found",
        DomainKernelError::MVarAlreadyAssigned { .. } => "mvar_already_assigned",
        DomainKernelError::UnassignedMVar { .. } => "unassigned_mvar",
        DomainKernelError::DuplicateHypothesis { .. } => "duplicate_hypothesis",
        DomainKernelError::UnboundBVar { .. } => "unbound_bvar",
        DomainKernelError::UnknownFVar { .. } => "unknown_fvar",
        DomainKernelError::UnknownConstant { .. } => "unknown_constant",
        DomainKernelError::InvalidUniverseArity { .. } => "invalid_universe_arity",
        DomainKernelError::KernelValueError { .. } => "kernel_value_error",
    }
}

fn format_message(err: &DomainKernelError) -> String {
    match err {
        DomainKernelError::TypeMismatch(details) => {
            let (expected, actual) = (&details.expected, &details.actual);
            format!("Type mismatch: expected {expected}, got {actual}")
        }
        DomainKernelError::DefEqMismatch { lhs, rhs } => {
            format!("Expressions are not definitionally equal: {lhs} vs {rhs}")
        }
        DomainKernelError::NotAPi { inferred_type, .. } => {
            format!("Expected Pi type, got {inferred_type}")
        }
        DomainKernelError::NotASort { inferred_type, .. } => {
            format!("Expected Sort, got {inferred_type}")
        }
        DomainKernelError::UniverseMismatch { lhs, rhs } => {
            format!("Universe level mismatch: {lhs} vs {rhs}")
        }
        DomainKernelError::UnificationFailed { lhs, rhs, reason } => {
            format!("Unification failed between {lhs} and {rhs}: {reason}")
        }
        DomainKernelError::OccursCheckFailed { mvar_id, candidate } => {
            format!("Occurs check failed for ?{mvar_id} in {candidate}")
        }
        DomainKernelError::MVarNotFound { mvar_id } => {
            format!("Metavariable not found: ?{mvar_id}")
        }
        DomainKernelError::MVarAlreadyAssigned { mvar_id } => {
            format!("Metavariable ?{mvar_id} is already assigned")
        }
        DomainKernelError::UnassignedMVar { mvar_id } => {
            format!("Metavariable ?{mvar_id} is unassigned")
        }
        DomainKernelError::DuplicateHypothesis { name, goal_id } => match goal_id {
            Some(gid) => format!("Duplicate hypothesis '{name}' in goal {gid}"),
            None => format!("Duplicate hypothesis '{name}'"),
        },
        DomainKernelError::UnboundBVar { idx, context_len } => {
            format!("Unbound bound variable #{idx} (context length: {context_len})")
        }
        DomainKernelError::UnknownFVar { name } => format!("Unknown free variable: {name}"),
        DomainKernelError::UnknownConstant { name } => format!("Unknown constant: {name}"),
        DomainKernelError::InvalidUniverseArity {
            name,
            expected,
            actual,
        } => {
            format!("Invalid universe level count for '{name}': expected {expected}, got {actual}")
        }
        DomainKernelError::KernelValueError { message, .. } => {
            format!("Kernel value error: {message}")
        }
    }
}

fn attach_structured_fields(exc: &Bound<'_, PyAny>, err: &DomainKernelError) {
    match err {
        DomainKernelError::TypeMismatch(details) => {
            let _ = exc.setattr("expected", details.expected.clone());
            let _ = exc.setattr("actual", details.actual.clone());
            let _ = exc.setattr("expr", details.context_expr.clone());
        }
        DomainKernelError::DefEqMismatch { lhs, rhs } => {
            let _ = exc.setattr("lhs", lhs.clone());
            let _ = exc.setattr("rhs", rhs.clone());
        }
        DomainKernelError::NotAPi {
            expr,
            inferred_type,
        }
        | DomainKernelError::NotASort {
            expr,
            inferred_type,
        } => {
            let _ = exc.setattr("expr", expr.clone());
            let _ = exc.setattr("inferred_type", inferred_type.clone());
        }
        DomainKernelError::UniverseMismatch { lhs, rhs } => {
            let _ = exc.setattr("lhs", lhs.clone());
            let _ = exc.setattr("rhs", rhs.clone());
        }
        DomainKernelError::UnificationFailed { lhs, rhs, .. } => {
            let _ = exc.setattr("lhs", lhs.clone());
            let _ = exc.setattr("rhs", rhs.clone());
        }
        DomainKernelError::OccursCheckFailed { mvar_id, candidate } => {
            let _ = exc.setattr("mvar_id", mvar_id.as_str());
            let _ = exc.setattr("expr", candidate.clone());
        }
        DomainKernelError::MVarNotFound { mvar_id }
        | DomainKernelError::MVarAlreadyAssigned { mvar_id }
        | DomainKernelError::UnassignedMVar { mvar_id } => {
            let _ = exc.setattr("mvar_id", mvar_id.as_str());
        }
        DomainKernelError::DuplicateHypothesis { name, goal_id } => {
            let _ = exc.setattr("name", name.as_str());
            let _ = exc.setattr("goal_id", goal_id.as_deref());
        }
        DomainKernelError::UnboundBVar { idx, context_len } => {
            let _ = exc.setattr("idx", *idx);
            let _ = exc.setattr("context_len", *context_len);
        }
        DomainKernelError::UnknownFVar { name } | DomainKernelError::UnknownConstant { name } => {
            let _ = exc.setattr("name", name.as_str());
        }
        DomainKernelError::InvalidUniverseArity {
            name,
            expected,
            actual,
        } => {
            let _ = exc.setattr("name", name.as_str());
            let _ = exc.setattr("expected", *expected);
            let _ = exc.setattr("actual", *actual);
        }
        DomainKernelError::KernelValueError { expr, .. } => {
            let _ = exc.setattr("expr", expr.clone());
        }
    }
}

impl From<StateError> for PyErr {
    fn from(err: StateError) -> PyErr {
        Python::attach(|py| build_state_py_err(py, err))
    }
}

fn build_state_py_err(py: Python<'_>, err: StateError) -> PyErr {
    let (message, code) = match &err {
        StateError::TransactionError {
            transaction_id,
            reason,
            message,
        } => {
            let message = match transaction_id {
                Some(id) => {
                    format!("Transaction error (transaction_id={id}, reason={reason}): {message}")
                }
                None => format!("Transaction error (reason={reason}): {message}"),
            };
            (message, "transaction_error")
        }
        StateError::InvalidProofState { message, .. } => (
            format!("Invalid proof state: {message}"),
            "invalid_proof_state",
        ),
    };
    let cls = py.get_type::<ElaborationStateError>();
    let Ok(exc_inst) = cls.call1((message.clone(),)) else {
        return PyRuntimeError::new_err(message);
    };
    let _ = exc_inst.setattr("code", code);
    match &err {
        StateError::TransactionError {
            transaction_id,
            reason,
            ..
        } => {
            let _ = exc_inst.setattr("transaction_id", *transaction_id);
            let _ = exc_inst.setattr("reason", reason.as_str());
        }
        StateError::InvalidProofState { goal_id, .. } => {
            let _ = exc_inst.setattr("goal_id", goal_id.as_deref());
        }
    }
    PyErr::from_value(exc_inst)
}

impl From<DomainElaborationError> for PyErr {
    fn from(err: DomainElaborationError) -> PyErr {
        Python::attach(|py| build_elaboration_py_err(py, err))
    }
}

fn build_elaboration_py_err(py: Python<'_>, err: DomainElaborationError) -> PyErr {
    // A kernel-judged failure is only wrapped: it surfaces as the parent
    // `ElaborationError` (no State/Value child), with the original kernel
    // exception chained as `__cause__` so the traceback keeps both.
    if let DomainElaborationError::KernelError(kernel) = &err {
        let cause = build_py_err(py, (**kernel).clone());
        let message = format_message(kernel);
        let cls = py.get_type::<ElaborationError>();
        let Ok(exc_inst) = cls.call1((message.clone(),)) else {
            return PyRuntimeError::new_err(message);
        };
        let _ = exc_inst.setattr("code", error_code(kernel));
        let _ = exc_inst.setattr("__cause__", cause.value(py));
        let _ = exc_inst.setattr("__suppress_context__", true);
        return PyErr::from_value(exc_inst);
    }
    let (message, code) = match &err {
        DomainElaborationError::StateError(state) => return build_state_py_err(py, state.clone()),
        DomainElaborationError::KernelError(_) => unreachable!("handled above"),
        DomainElaborationError::InvalidValue { message, .. } => {
            (format!("Invalid value: {message}"), "invalid_value")
        }
        DomainElaborationError::TypeMismatch(details) => (
            format!(
                "Type mismatch: expected {}, got {}",
                details.expected, details.actual
            ),
            "type_mismatch",
        ),
        DomainElaborationError::UnknownFVar { name } => {
            (format!("Unknown free variable: {name}"), "unknown_fvar")
        }
        DomainElaborationError::NotASort { inferred_type, .. } => {
            (format!("Expected Sort, got {inferred_type}"), "not_a_sort")
        }
    };
    let cls = py.get_type::<ElaborationValueError>();
    let Ok(exc_inst) = cls.call1((message.clone(),)) else {
        return PyRuntimeError::new_err(message);
    };
    let _ = exc_inst.setattr("code", code);
    match &err {
        DomainElaborationError::StateError(_) | DomainElaborationError::KernelError(_) => {}
        DomainElaborationError::InvalidValue { expr, .. } => {
            let _ = exc_inst.setattr("expr", expr.clone());
        }
        DomainElaborationError::TypeMismatch(details) => {
            let _ = exc_inst.setattr("expected", details.expected.clone());
            let _ = exc_inst.setattr("actual", details.actual.clone());
            let _ = exc_inst.setattr("expr", details.context_expr.clone());
        }
        DomainElaborationError::UnknownFVar { name } => {
            let _ = exc_inst.setattr("name", name.as_str());
        }
        DomainElaborationError::NotASort {
            expr,
            inferred_type,
        } => {
            let _ = exc_inst.setattr("expr", expr.clone());
            let _ = exc_inst.setattr("inferred_type", inferred_type.clone());
        }
    }
    PyErr::from_value(exc_inst)
}

impl From<DomainBuilderError> for PyErr {
    fn from(err: DomainBuilderError) -> PyErr {
        Python::attach(|py| build_builder_py_err(py, err))
    }
}

fn build_builder_py_err(py: Python<'_>, err: DomainBuilderError) -> PyErr {
    // A failure judged by a lower layer is only wrapped: it surfaces as
    // `BuilderError`, with the original elaboration/kernel exception
    // chained as `__cause__` so the traceback keeps both. The builder's
    // own judgments surface directly, with no cause.
    let (message, code, cause) = match &err {
        DomainBuilderError::BuilderError { message, target } => {
            let message = match target {
                Some(t) => format!("Builder error for '{t}': {message}"),
                None => format!("Builder error: {message}"),
            };
            (message, "builder_error".to_string(), None)
        }
        DomainBuilderError::ElaborationError(elaboration) => {
            let cause = build_elaboration_py_err(py, (**elaboration).clone());
            let (message, code) = cause_message_and_code(py, &cause);
            (message, code, Some(cause))
        }
        DomainBuilderError::KernelError(kernel) => {
            let cause = build_py_err(py, (**kernel).clone());
            let (message, code) = cause_message_and_code(py, &cause);
            (message, code, Some(cause))
        }
    };
    let cls = py.get_type::<BuilderError>();
    let Ok(exc_inst) = cls.call1((message.clone(),)) else {
        return PyRuntimeError::new_err(message);
    };
    let _ = exc_inst.setattr("code", code);
    match &err {
        DomainBuilderError::BuilderError { target, .. } => {
            let _ = exc_inst.setattr("name", target.as_deref());
        }
        DomainBuilderError::ElaborationError(_) | DomainBuilderError::KernelError(_) => {}
    }
    if let Some(cause) = cause {
        let _ = exc_inst.setattr("__cause__", cause.value(py));
        let _ = exc_inst.setattr("__suppress_context__", true);
    }
    PyErr::from_value(exc_inst)
}

/// Read back the message and `code` of an already-built cause exception,
/// so the wrapping `BuilderError` carries the same wording and code.
fn cause_message_and_code(py: Python<'_>, cause: &PyErr) -> (String, String) {
    let value = cause.value(py);
    let message = value
        .str()
        .map(|text| text.to_string_lossy().into_owned())
        .unwrap_or_else(|_| cause.to_string());
    let code = value
        .getattr("code")
        .and_then(|code| code.extract::<String>())
        .unwrap_or_else(|_| "builder_error".to_string());
    (message, code)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("CoreError", py.get_type::<CoreError>())?;
    m.add("KernelError", py.get_type::<KernelError>())?;
    m.add("KernelTypeError", py.get_type::<KernelTypeError>())?;
    m.add("KernelStateError", py.get_type::<KernelStateError>())?;
    m.add("KernelValueError", py.get_type::<KernelValueError>())?;
    m.add("ElaborationError", py.get_type::<ElaborationError>())?;
    m.add(
        "ElaborationStateError",
        py.get_type::<ElaborationStateError>(),
    )?;
    m.add(
        "ElaborationValueError",
        py.get_type::<ElaborationValueError>(),
    )?;
    m.add("BuilderError", py.get_type::<BuilderError>())?;

    Ok(())
}
