//! `Nat` bundle specifications.
//!
//! The definitions are the specification for the accelerated
//! operations in `kernel::primitive::nat`; in particular the
//! definitions give `Nat.mod n 0 = 0` and `Nat.div n 0 = n`.

use std::sync::LazyLock;

use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

use crate::builders::expr::spec_expr::{
    app, const_, const_at, fvar, lam, nat_binary_ty, nat_cases_on, nat_rec, nat_succ, nat_ty, pi,
    sort_prop, sort_type, type_level,
};

pub(crate) static NAT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Nat".to_string(),
    ty: sort_type(),
    constructors: vec![
        ("Nat.zero".to_string(), nat_ty()),
        ("Nat.succ".to_string(), pi(vec![("n", nat_ty())], nat_ty())),
    ],
});

pub(crate) static NAT_ADD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.add".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            fvar("m"),
            lam(
                vec![("n", nat_ty()), ("ih", nat_ty())],
                nat_succ(fvar("ih")),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_SUB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.sub".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            fvar("n"),
            lam(
                vec![("m", nat_ty()), ("ih", nat_ty())],
                nat_rec(
                    const_("Nat.zero"),
                    lam(vec![("k", nat_ty()), ("_", nat_ty())], fvar("k")),
                    fvar("ih"),
                ),
            ),
            fvar("m"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_MUL_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.mul".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            const_("Nat.zero"),
            lam(
                vec![("n", nat_ty()), ("ih", nat_ty())],
                app(const_("Nat.add"), vec![fvar("ih"), fvar("m")]),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_MOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.mod".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            const_("Nat.zero"),
            lam(
                vec![("n_ih", nat_ty()), ("ih", nat_ty())],
                nat_cases_on(
                    app(const_("Nat.sub"), vec![fvar("m"), nat_succ(fvar("ih"))]),
                    const_("Nat.zero"),
                    lam(vec![("k", nat_ty())], nat_succ(fvar("ih"))),
                ),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.div".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            const_("Nat.zero"),
            lam(
                vec![("n_ih", nat_ty()), ("ih", nat_ty())],
                nat_cases_on(
                    app(
                        const_("Nat.sub"),
                        vec![
                            fvar("m"),
                            nat_succ(app(const_("Nat.mod"), vec![fvar("n_ih"), fvar("m")])),
                        ],
                    ),
                    nat_succ(fvar("ih")),
                    lam(vec![("k", nat_ty())], fvar("ih")),
                ),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_LE_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.le".to_string(),
    ty: pi(vec![("n", nat_ty()), ("m", nat_ty())], sort_prop()),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        app(
            const_at("Exists", vec![type_level()]),
            vec![
                nat_ty(),
                lam(
                    vec![("k", nat_ty())],
                    app(
                        const_at("Eq", vec![type_level()]),
                        vec![
                            nat_ty(),
                            app(const_("Nat.add"), vec![fvar("n"), fvar("k")]),
                            fvar("m"),
                        ],
                    ),
                ),
            ],
        ),
    ),
    is_opaque: false,
});
