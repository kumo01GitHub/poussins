//! `Bool` bundle specification.

use std::sync::LazyLock;

use crate::builders::expr::spec_expr::{bool_ty, sort_type};
use crate::elaborator::spec::InductiveSpec;

pub(crate) static BOOL_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Bool".to_string(),
    ty: sort_type(),
    constructors: vec![
        ("Bool.true".to_string(), bool_ty()),
        ("Bool.false".to_string(), bool_ty()),
    ],
});
