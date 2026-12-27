"""Equality declarations.

``EQ_SPEC`` and the derived ``EQ_SYMM_SPEC`` / ``EQ_TRANS_SPEC``
are held in Rust (preset) and re-exported here.
"""
from __future__ import annotations

from .._core import EQ_SPEC, EQ_SYMM_SPEC, EQ_TRANS_SPEC

__all__ = [
    "EQ_SPEC",
    "EQ_SYMM_SPEC",
    "EQ_TRANS_SPEC",
]
