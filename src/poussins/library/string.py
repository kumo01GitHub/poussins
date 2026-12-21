"""String declarations.

``String`` is a list of Unicode code points, matching the values of
Python ``str``: lone surrogates are ordinary code points, and
encodability (e.g. to UTF-8) is a predicate on strings rather than a
separate type. ``Bytes`` is a different type, connected by
encode/decode.
"""

from __future__ import annotations

from ..core import (
    SORT_TYPE,
    DefinitionSpec,
    InductiveSpec,
    app,
    const_,
    lit,
    pi,
)

# 0x10FFFF = 1114111 in decimal, which is how the bound appears in
# tactic contexts (``le_max : Nat.le value Nat(1114111)``).
MAX_UNICODE_CODE_POINT = 0x10FFFF

# The bound as an Expr constant, so the specification below references
# the constant instead of embedding a literal call. It is not a
# declaration in the environment; its entity happens to be a literal.
UNICODE_CODE_POINT_MAX = lit(MAX_UNICODE_CODE_POINT)

UNICODE_CODE_POINT_SPEC = InductiveSpec(
    name="UnicodeCodePoint",
    ty=SORT_TYPE,
    constructors=(
        (
            "UnicodeCodePoint.mk",
            pi(
                (
                    ("value", const_("Nat")),
                    (
                        "le_max",
                        app(
                            const_("Nat.le"),
                            "value",
                            UNICODE_CODE_POINT_MAX,
                        ),
                    ),
                ),
                const_("UnicodeCodePoint"),
            ),
        ),
    ),
)

STRING_SPEC = DefinitionSpec(
    name="String",
    ty=SORT_TYPE,
    value=app(
        const_("List", univ_levels=(SORT_TYPE.level,)),
        const_("UnicodeCodePoint"),
    ),
)
