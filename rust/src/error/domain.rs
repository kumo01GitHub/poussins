//! Pure Rust domain error definitions for the poussins core engine.
//!
//! # Architecture & Boundary Rules
//! - **Pure Data Definition Only**: Defines domain error enums and their payload fields.
//!   Do NOT add PyO3 conversions, Python error codes, or user-facing message formatting here.
//! - **Pure Rust Core**: MUST NOT depend on PyO3 (`Py`, `Bound`, `PyErr`, etc.) or acquire
//!   the Python GIL.
//! - **Boundary Conversion**: Translation into Python exception classes (`CoreError` ->
//!   `KernelError` -> `KernelTypeError` / `KernelStateError` / `KernelValueError`,
//!   `CoreError` -> `ElaborationError` -> `ElaborationStateError` /
//!   `ElaborationValueError`, and
//!   `CoreError` -> `BuilderError`) belongs exclusively in `crate::error::handler`.

use crate::ast::expr::Expr;
use crate::ast::univ_level::UnivLevel;

/// Leaf exception class at the Python `_core` boundary. Variant names are
/// exactly the Python exception class names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCategory {
    KernelTypeError,
    KernelStateError,
    KernelValueError,
    ElaborationError,
    ElaborationStateError,
    ElaborationValueError,
    BuilderError,
}

/// Structured domain error covering kernel typing/equality, unification,
/// proof-state transitions, and builder/AST validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeMismatchError {
    pub expected: Expr,
    pub actual: Expr,
    pub context_expr: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelError {
    // KernelTypeError family
    TypeMismatch(Box<TypeMismatchError>),
    DefEqMismatch {
        lhs: Expr,
        rhs: Expr,
    },
    NotAPi {
        expr: Expr,
        inferred_type: Expr,
    },
    NotASort {
        expr: Expr,
        inferred_type: Expr,
    },
    UniverseMismatch {
        lhs: UnivLevel,
        rhs: UnivLevel,
    },
    UnificationFailed {
        lhs: Expr,
        rhs: Expr,
        reason: String,
    },
    OccursCheckFailed {
        mvar_id: String,
        candidate: Expr,
    },

    // KernelStateError family
    MVarNotFound {
        mvar_id: String,
    },
    MVarAlreadyAssigned {
        mvar_id: String,
    },
    UnassignedMVar {
        mvar_id: String,
    },
    DuplicateHypothesis {
        name: String,
        goal_id: Option<String>,
    },
    // KernelValueError family
    UnboundBVar {
        idx: usize,
        context_len: usize,
    },
    UnknownFVar {
        name: String,
    },
    UnknownConstant {
        name: String,
    },
    InvalidUniverseArity {
        name: String,
        expected: usize,
        actual: usize,
    },
    /// Generic kernel value validation failure, named after its Python
    /// exception class `KernelValueError` (code `kernel_value_error`).
    KernelValueError {
        message: String,
        expr: Option<Expr>,
    },
}

impl KernelError {
    pub fn type_mismatch(expected: Expr, actual: Expr, context_expr: Option<Expr>) -> Self {
        Self::TypeMismatch(Box::new(TypeMismatchError {
            expected,
            actual,
            context_expr,
        }))
    }

    /// Return which leaf `CoreError` subclass this error maps to at the Python boundary.
    pub const fn category(&self) -> ErrorCategory {
        match self {
            Self::TypeMismatch(_)
            | Self::DefEqMismatch { .. }
            | Self::NotAPi { .. }
            | Self::NotASort { .. }
            | Self::UniverseMismatch { .. }
            | Self::UnificationFailed { .. }
            | Self::OccursCheckFailed { .. } => ErrorCategory::KernelTypeError,

            Self::MVarNotFound { .. }
            | Self::MVarAlreadyAssigned { .. }
            | Self::UnassignedMVar { .. }
            | Self::DuplicateHypothesis { .. } => ErrorCategory::KernelStateError,

            Self::UnboundBVar { .. }
            | Self::UnknownFVar { .. }
            | Self::UnknownConstant { .. }
            | Self::InvalidUniverseArity { .. }
            | Self::KernelValueError { .. } => ErrorCategory::KernelValueError,
        }
    }
}

/// Domain error of the state layer: proof-session transaction failures and
/// invalid proof-session / proof-manager state.
///
/// The state layer (`Session`) returns this type in `Result` and never
/// raises Python exceptions itself. Conversion into the Python
/// `ElaborationStateError` exception class happens only
/// at the elaboration-layer boundary (`ProofManager`), through
/// `crate::error::handler`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateError {
    /// A transaction operation failed; surfaces as `ElaborationStateError`.
    TransactionError {
        transaction_id: Option<u64>,
        reason: String,
        message: String,
    },
    /// The proof session / manager state is invalid; surfaces as
    /// `ElaborationStateError`.
    InvalidProofState {
        message: String,
        goal_id: Option<String>,
    },
}

impl StateError {
    pub fn transaction_error(transaction_id: Option<u64>, reason: &str, message: String) -> Self {
        Self::TransactionError {
            transaction_id,
            reason: reason.to_string(),
            message,
        }
    }

    pub fn invalid_proof_state(message: String) -> Self {
        Self::InvalidProofState {
            message,
            goal_id: None,
        }
    }

    /// Return which leaf `CoreError` subclass this error maps to at the Python boundary.
    pub const fn category(&self) -> ErrorCategory {
        match self {
            Self::TransactionError { .. } | Self::InvalidProofState { .. } => {
                ErrorCategory::ElaborationStateError
            }
        }
    }
}

/// Domain error of the elaboration layer, returned by `engine`, `calc`,
/// and `unification`.
///
/// The rule is who judged the failure. Failures the elaborator itself
/// judges split by what is wrong: `StateError` when the proof state does not
/// allow the operation (no active goal, subgoal already registered,
/// cyclic or unknown goal/metavariable), `InvalidValue` when a supplied value
/// is invalid (metavariables where none may appear, subgoal mismatch,
/// out-of-scope free variable, non-sort where a type is required,
/// unification failure judged as a type mismatch). A failure the kernel
/// judged is only wrapped, in `KernelError`, without a State/Value meaning of
/// its own.
///
/// Conversion into Python exceptions happens only at the boundary,
/// through `crate::error::handler`: `StateError` surfaces as
/// `ElaborationStateError`, the value kinds as `ElaborationValueError`,
/// and `KernelError` as the parent `ElaborationError` itself, with the
/// original kernel exception chained as `__cause__`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElaborationError {
    /// Proof-state failure; surfaces as `ElaborationStateError`.
    StateError(StateError),
    /// Invalid supplied value; surfaces as `ElaborationValueError`.
    InvalidValue { message: String, expr: Option<Expr> },
    /// Unification failure judged by the elaborator as a type mismatch;
    /// surfaces as `ElaborationValueError`.
    TypeMismatch(Box<TypeMismatchError>),
    /// Free variable outside the goal scope; surfaces as
    /// `ElaborationValueError`.
    UnknownFVar { name: String },
    /// Expression whose inferred type is not a sort where a type is
    /// required; surfaces as `ElaborationValueError`.
    NotASort { expr: Expr, inferred_type: Expr },
    /// Failure judged by the kernel, wrapped unchanged; surfaces as the
    /// parent `ElaborationError` with the kernel exception as `__cause__`.
    KernelError(Box<KernelError>),
}

impl ElaborationError {
    pub fn invalid_proof_state(message: String) -> Self {
        Self::StateError(StateError::invalid_proof_state(message))
    }

    pub fn invalid_value(message: String, expr: Option<Expr>) -> Self {
        Self::InvalidValue { message, expr }
    }

    pub fn type_mismatch(expected: Expr, actual: Expr, context_expr: Option<Expr>) -> Self {
        Self::TypeMismatch(Box::new(TypeMismatchError {
            expected,
            actual,
            context_expr,
        }))
    }

    /// Return which leaf `CoreError` subclass this error maps to at the Python boundary.
    pub const fn category(&self) -> ErrorCategory {
        match self {
            Self::StateError(_) => ErrorCategory::ElaborationStateError,
            Self::InvalidValue { .. }
            | Self::TypeMismatch(_)
            | Self::UnknownFVar { .. }
            | Self::NotASort { .. } => ErrorCategory::ElaborationValueError,
            Self::KernelError(_) => ErrorCategory::ElaborationError,
        }
    }
}

impl From<KernelError> for ElaborationError {
    fn from(err: KernelError) -> Self {
        Self::KernelError(Box::new(err))
    }
}

impl From<StateError> for ElaborationError {
    fn from(err: StateError) -> Self {
        Self::StateError(err)
    }
}

/// Domain error of the builder layer, returned by environment assembly
/// (`register_entry`, `register_primitive_bundle`).
///
/// The builder's own judgments (a primitive bundle declaration conflicting
/// with an existing declaration, an unknown bundle name) are the
/// `BuilderError` variant. Failures judged by a lower layer while
/// registering a bundle entry are only wrapped: `ElaborationError` for
/// elaborator judgments, `KernelError` for kernel judgments. The Python
/// and Rust interfaces stay separate — builders return this domain type,
/// never `PyResult` — and conversion into the Python `BuilderError`
/// exception happens only at the public entry boundary, through
/// `crate::error::handler`, chaining a wrapped failure as `__cause__`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuilderError {
    /// Builder-judged failure; surfaces as `BuilderError`.
    BuilderError {
        message: String,
        target: Option<String>,
    },
    /// Failure judged by the elaborator, wrapped unchanged; surfaces as
    /// `BuilderError` with the elaboration exception as `__cause__`.
    ElaborationError(Box<ElaborationError>),
    /// Failure judged by the kernel, wrapped unchanged; surfaces as
    /// `BuilderError` with the kernel exception as `__cause__`.
    KernelError(Box<KernelError>),
}

impl BuilderError {
    /// Return which leaf `CoreError` subclass this error maps to at the Python boundary.
    pub const fn category(&self) -> ErrorCategory {
        ErrorCategory::BuilderError
    }
}

impl From<ElaborationError> for BuilderError {
    fn from(err: ElaborationError) -> Self {
        Self::ElaborationError(Box::new(err))
    }
}

impl From<KernelError> for BuilderError {
    fn from(err: KernelError) -> Self {
        Self::KernelError(Box::new(err))
    }
}
