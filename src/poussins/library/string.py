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

MAX_UNICODE_CODE_POINT = 0x10FFFF

# The bound is a named constant declaration whose value is the literal,
# so the inductive specification below references the constant instead
# of embedding a literal, and contexts display the name.
UNICODE_CODE_POINT_MAX_SPEC = DefinitionSpec(
    name="UnicodeCodePoint.max",
    ty=const_("Nat"),
    value=lit(MAX_UNICODE_CODE_POINT),
)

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
                            const_("UnicodeCodePoint.max"),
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
