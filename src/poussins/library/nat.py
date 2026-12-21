"""Natural numbers declarations."""

from __future__ import annotations

from ..core import (
    SORT_PROP,
    SORT_TYPE,
    DefinitionSpec,
    InductiveSpec,
    app,
    cases_on_name,
    const_,
    lam,
    pi,
    rec_name,
)

NAT_SPEC = InductiveSpec(
    name="Nat",
    ty=SORT_TYPE,
    constructors=(
        ("Nat.zero", const_("Nat")),
        ("Nat.succ", pi((("n", const_("Nat")),), const_("Nat"))),
    ),
)

NAT_ADD_SPEC = DefinitionSpec(
    name="Nat.add",
    ty=pi(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        const_("Nat"),
    ),
    value=lam(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        app(
            const_(rec_name("Nat"), univ_levels=(SORT_TYPE.level,)),
            lam(
                (("_", const_("Nat")),),
                const_("Nat"),
            ),
            "m",
            lam(
                (
                    ("n", const_("Nat")),
                    ("ih", const_("Nat")),
                ),
                app(const_("Nat.succ"), "ih"),
            ),
            "n",
        ),
    ),
)

NAT_SUB_SPEC = DefinitionSpec(
    name="Nat.sub",
    ty=pi(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        const_("Nat"),
    ),
    value=lam(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        app(
            const_(rec_name("Nat"), univ_levels=(SORT_TYPE.level,)),
            lam(
                (("_", const_("Nat")),),
                const_("Nat"),
            ),
            "n",
            lam(
                (
                    ("m", const_("Nat")),
                    ("ih", const_("Nat")),
                ),
                app(
                    const_(rec_name("Nat"), univ_levels=(SORT_TYPE.level,)),
                    lam(
                        (("_", const_("Nat")),),
                        const_("Nat"),
                    ),
                    const_("Nat.zero"),
                    lam(
                        (
                            ("k", const_("Nat")),
                            ("_", const_("Nat")),
                        ),
                        "k",
                    ),
                    "ih",
                ),
            ),
            "m",
        ),
    ),
)

NAT_MUL_SPEC = DefinitionSpec(
    name="Nat.mul",
    ty=pi(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        const_("Nat"),
    ),
    value=lam(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        app(
            const_(rec_name("Nat"), univ_levels=(SORT_TYPE.level,)),
            lam(
                (("_", const_("Nat")),),
                const_("Nat"),
            ),
            const_("Nat.zero"),
            lam(
                (
                    ("n", const_("Nat")),
                    ("ih", const_("Nat")),
                ),
                app(const_("Nat.add"), "ih", "m"),
            ),
            "n",
        ),
    ),
)

NAT_MOD_SPEC = DefinitionSpec(
    name="Nat.mod",
    ty=pi(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        const_("Nat"),
    ),
    value=lam(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        app(
            const_(rec_name("Nat"), univ_levels=(SORT_TYPE.level,)),
            lam(
                (("_", const_("Nat")),),
                const_("Nat"),
            ),
            const_("Nat.zero"),
            lam(
                (
                    ("n_ih", const_("Nat")),
                    ("ih", const_("Nat")),
                ),
                app(
                    const_(cases_on_name("Nat"), univ_levels=(SORT_TYPE.level,)),
                    lam(
                        (("_", const_("Nat")),),
                        const_("Nat"),
                    ),
                    app(
                        const_("Nat.sub"),
                        "m",
                        app(const_("Nat.succ"), "ih"),
                    ),
                    const_("Nat.zero"),
                    lam(
                        (("k", const_("Nat")),),
                        app(const_("Nat.succ"), "ih"),
                    ),
                ),
            ),
            "n",
        ),
    ),
)

NAT_DIV_SPEC = DefinitionSpec(
    name="Nat.div",
    ty=pi(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        const_("Nat"),
    ),
    value=lam(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        app(
            const_(rec_name("Nat"), univ_levels=(SORT_TYPE.level,)),
            lam(
                (("_", const_("Nat")),),
                const_("Nat"),
            ),
            const_("Nat.zero"),
            lam(
                (
                    ("n_ih", const_("Nat")),
                    ("ih", const_("Nat")),
                ),
                app(
                    const_(cases_on_name("Nat"), univ_levels=(SORT_TYPE.level,)),
                    lam(
                        (("_", const_("Nat")),),
                        const_("Nat"),
                    ),
                    app(
                        const_("Nat.sub"),
                        "m",
                        app(
                            const_("Nat.succ"),
                            app(const_("Nat.mod"), "n_ih", "m"),
                        ),
                    ),
                    app(const_("Nat.succ"), "ih"),
                    lam(
                        (("k", const_("Nat")),),
                        "ih",
                    ),
                ),
            ),
            "n",
        ),
    ),
)

NAT_LE_SPEC = DefinitionSpec(
    name="Nat.le",
    ty=pi(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        SORT_PROP,
    ),
    value=lam(
        (
            ("n", const_("Nat")),
            ("m", const_("Nat")),
        ),
        app(
            const_("Exists", univ_levels=(SORT_TYPE.level,)),
            const_("Nat"),
            lam(
                (("k", const_("Nat")),),
                app(
                    const_("Eq", univ_levels=(SORT_TYPE.level,)),
                    const_("Nat"),
                    app(const_("Nat.add"), "n", "k"),
                    "m",
                ),
            ),
        ),
    ),
)
