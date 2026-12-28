//! Pure Rust domain error definitions for the poussins core engine.
//!
//! # Architecture & Boundary Rules
//! - **Pure Data Definition Only**: Defines domain error enums and their payload fields.
//!   Do NOT add PyO3 conversions, Python error codes, or user-facing message formatting here.
//! - **Pure Rust Core**: MUST NOT depend on PyO3 (`Py`, `Bound`, `PyErr`, etc.) or acquire
//!   the Python GIL.
//! - **Boundary Conversion**: Translation into Python exception classes (`CoreError` ->
//!   `KernelError` -> `KernelTypeError` / `KernelStateError` / `KernelValueError`,
//!   `CoreError` -> `ElaborationError` -> `ElaborationStateError` ->
//!   `ElaborationTransactionError`, and
//!   `CoreError` -> `BuilderError`) belongs exclusively in `crate::error::handler`.

use crate::ast::expr::Expr;
use crate::ast::univ_level::UnivLevel;

/// High-level leaf exception class category exposed at the Python `_core` boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCategory {
    KernelType,
    KernelState,
    KernelValue,
    ElaborationState,
    ElaborationTransaction,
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
    GoalNotFound {
        goal_id: String,
    },
    MVarNotFound {
        mvar_id: String,
    },
    MVarAlreadyAssigned {
        mvar_id: String,
    },
    UnassignedMVar {
        mvar_id: String,
    },
    HypothesisNotFound {
        name: String,
        goal_id: Option<String>,
    },
    DuplicateHypothesis {
        name: String,
        goal_id: Option<String>,
    },
    InvalidProofState {
        message: String,
        goal_id: Option<String>,
    },

    // ElaborationTransactionError family: session transaction
    // tree failures. The session is not part of the kernel, so these must
    // not surface as kernel errors.
    TransactionFailure {
        transaction_id: Option<u64>,
        reason: String,
        message: String,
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

    pub fn transaction_failure(transaction_id: Option<u64>, reason: &str, message: String) -> Self {
        Self::TransactionFailure {
            transaction_id,
            reason: reason.to_string(),
            message,
        }
    }

    pub fn proof_state_failure(message: String) -> Self {
        Self::InvalidProofState {
            message,
            goal_id: None,
        }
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

            Self::GoalNotFound { .. }
            | Self::MVarNotFound { .. }
            | Self::MVarAlreadyAssigned { .. }
            | Self::UnassignedMVar { .. }
            | Self::HypothesisNotFound { .. }
            | Self::DuplicateHypothesis { .. } => ErrorCategory::KernelState,

            Self::TransactionFailure { .. } => ErrorCategory::ElaborationTransaction,

            // Proof state is owned by the session / proof manager, not the
            // kernel, so it surfaces under ElaborationError.
            Self::InvalidProofState { .. } => ErrorCategory::ElaborationState,

            Self::UnboundBVar { .. }
            | Self::UnknownFVar { .. }
            | Self::UnknownConstant { .. }
            | Self::InvalidUniverseArity { .. }
            | Self::InvalidValue { .. } => ErrorCategory::KernelValue,

            Self::BuilderFailure { .. } => ErrorCategory::Builder,
        }
    }
}
