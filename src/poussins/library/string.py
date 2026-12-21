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
                            lit(MAX_UNICODE_CODE_POINT),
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
