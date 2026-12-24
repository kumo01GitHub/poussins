//! Bundle specifications held in Rust.
//!
//! This module only holds the `Spec` definitions (`LazyLock` statics).
//! Bundle assembly and registration live in `builders::environment`;
//! the expression-construction helpers used inside the specifications
//! live in `builders::expr::spec_expr`. A specification carries no
//! primitive information: which entries are primitive is decided by
//! the bundle definition, and Python only chooses whether to enable
//! a bundle when building an environment.

pub(crate) mod eq;
pub(crate) mod exists;
pub(crate) mod int;
pub(crate) mod list;
pub(crate) mod nat;
pub(crate) mod py_exception;
pub(crate) mod result;
pub(crate) mod string;
