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

/// High-level leaf exception class category exposed at the Python `_core` boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCategory {
    KernelType,
    KernelState,
    KernelValue,
    Elaboration,
    ElaborationState,
    ElaborationValue,
    Builder,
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
    InvalidValue {
        message: String,
        expr: Option<Expr>,
    },

    // BuilderError family
    BuilderFailure {
        message: String,
        target: Option<String>,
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
            | Self::OccursCheckFailed { .. } => ErrorCategory::KernelType,

            Self::MVarNotFound { .. }
            | Self::MVarAlreadyAssigned { .. }
            | Self::UnassignedMVar { .. }
            | Self::DuplicateHypothesis { .. } => ErrorCategory::KernelState,

            Self::UnboundBVar { .. }
            | Self::UnknownFVar { .. }
            | Self::UnknownConstant { .. }
            | Self::InvalidUniverseArity { .. }
            | Self::InvalidValue { .. } => ErrorCategory::KernelValue,

            Self::BuilderFailure { .. } => ErrorCategory::Builder,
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
    Transaction {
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
    pub fn transaction(transaction_id: Option<u64>, reason: &str, message: String) -> Self {
        Self::Transaction {
            transaction_id,
            reason: reason.to_string(),
            message,
        }
    }

    pub fn proof_state(message: String) -> Self {
        Self::InvalidProofState {
            message,
            goal_id: None,
        }
    }

    /// Return which leaf `CoreError` subclass this error maps to at the Python boundary.
    pub const fn category(&self) -> ErrorCategory {
        match self {
            Self::Transaction { .. } | Self::InvalidProofState { .. } => {
                ErrorCategory::ElaborationState
            }
        }
    }
}

/// Domain error of the elaboration layer, returned by `engine`, `calc`,
/// and `unification`.
///
/// The rule is who judged the failure. Failures the elaborator itself
/// judges split by what is wrong: `State` when the proof state does not
/// allow the operation (no active goal, subgoal already registered,
/// cyclic or unknown goal/metavariable), `Value` when a supplied value
/// is invalid (metavariables where none may appear, subgoal mismatch,
/// out-of-scope free variable, non-sort where a type is required,
/// unification failure judged as a type mismatch). A failure the kernel
/// judged is only wrapped, in `Kernel`, without a State/Value meaning of
/// its own.
///
/// Conversion into Python exceptions happens only at the boundary,
/// through `crate::error::handler`: `State` surfaces as
/// `ElaborationStateError`, the value kinds as `ElaborationValueError`,
/// and `Kernel` as the parent `ElaborationError` itself, with the
/// original kernel exception chained as `__cause__`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElaborationError {
    /// Proof-state failure; surfaces as `ElaborationStateError`.
    State(StateError),
    /// Invalid supplied value; surfaces as `ElaborationValueError`.
    Value { message: String, expr: Option<Expr> },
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
    Kernel(Box<KernelError>),
}

impl ElaborationError {
    pub fn state(message: String) -> Self {
        Self::State(StateError::proof_state(message))
    }

    pub fn value(message: String, expr: Option<Expr>) -> Self {
        Self::Value { message, expr }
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
            Self::State(_) => ErrorCategory::ElaborationState,
            Self::Value { .. }
            | Self::TypeMismatch(_)
            | Self::UnknownFVar { .. }
            | Self::NotASort { .. } => ErrorCategory::ElaborationValue,
            Self::Kernel(_) => ErrorCategory::Elaboration,
        }
    }
}

impl From<KernelError> for ElaborationError {
    fn from(err: KernelError) -> Self {
        Self::Kernel(Box::new(err))
    }
}

impl From<StateError> for ElaborationError {
    fn from(err: StateError) -> Self {
        Self::State(err)
    }
}
