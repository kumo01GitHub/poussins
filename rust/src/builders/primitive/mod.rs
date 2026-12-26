//! Primitive bundle definitions, one module per bundle.
//!
//! A primitive bundle is the only route that marks declarations
//! primitive (`is_prim`). Python chooses bundles by name through the
//! separate `primitives` argument of `environment`, never by mixing
//! them into the specification list. Each bundle's contents, and
//! which entries are primitive, are defined in the per-type module
//! (`nat`, `string`, `int`, `float`); the specifications themselves live in
//! `builders::preset` and carry no primitive information.
//! Registration of a named bundle into an environment is the
//! environment builder's work and lives in `builders::environment`.

pub(super) mod float;
pub(super) mod int;
pub(super) mod nat;
pub(super) mod string;
