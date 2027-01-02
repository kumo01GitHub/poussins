"""Quotient type framework wrapper."""

from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, override

from ...core import (
    SORT_TYPE,
    Environment,
    EPi,
    Expr,
    app,
    const_,
    declare_axiom,
    declare_definition,
    declare_inductive,
    ind_rec_name,
    var,
)
from ...errors import FrameworkError
from ...library import EQ_SPEC
from ...library.quot import (
    QUOT_LIFT_SPEC,
    QUOT_SOUND_SPEC,
    QUOT_SPEC,
)
from ..bound_var import BindableMixin
from ..definition import Definition
from ..environment import _current_env
from ..inductive import Inductive


@dataclass(frozen=True, init=False)
class Quot(BindableMixin):
    """Quotient type framework wrapper.

    Allows clean DSL syntax based on explicit AST expressions:
        q = Quot[rel](a)
        Quot[rel].sound(a, b, h)
        Quot[rel].lift(type_b, f, compat, q)
        Quot[rel].ind(motive, h, q)
    """

    env: ClassVar[Environment | None] = None
    value: Expr

    @staticmethod
    def _unbound() -> FrameworkError:
        return FrameworkError(
            "Quot must be bound to a relation before constructing or "
            + "operating on quotient values: use Quot[relation]. "
            + "Quot.declare(env) is the entry point for registering the "
            + "quotient declarations in an environment."
        )

    def __init__(self, a: Quot | Inductive | Expr | str) -> None:
        """Construct (Quot.mk .{u} A rel a) or a named quotient variable."""
        raise Quot._unbound()

    @classmethod
    def type_ref(cls) -> Expr:
        """Return the type expression of the quotient type."""
        env = cls.env
        return const_(
            QUOT_SPEC.name,
            env=env if env is not None else _current_env.get(),
            univ_levels=(SORT_TYPE.level,),
        )

    @property
    def type(self) -> Expr:
        """Return the type expression of the quotient type."""
        return self.type_ref()

    @property
    @override
    def bound_type(self) -> Expr:
        """Return the type of the bound variable."""
        return self.type

    @property
    @override
    def bound_value(self) -> Expr:
        """Return the value of the bound variable."""
        return self.value

    @classmethod
    def declare(cls, env: Environment) -> None:
        """Declare quotient specifications in the environment."""
        declare_inductive(env, QUOT_SPEC)
        declare_axiom(env, QUOT_SOUND_SPEC)
        declare_definition(env, QUOT_LIFT_SPEC)
        cls.env = env

    @classmethod
    def rel(cls) -> Expr:
        """Return the equivalence relation associated with this quotient type."""
        raise Quot._unbound()

    @classmethod
    def mk(cls, a: Quot | Inductive | Expr | str) -> Quot:
        """Construct (Quot.mk .{u} A rel a)."""
        raise Quot._unbound()

    @classmethod
    def sound(
        cls,
        a: Quot | Inductive | Expr | str,
        b: Quot | Inductive | Expr | str,
        h: Expr | str | None = None,
    ) -> Expr:
        """Construct (Quot.sound .{u} A r a b h)."""
        raise Quot._unbound()

    @classmethod
    def lift(
        cls,
        type_b: Expr | str,
        f: Definition | Expr | str,
        compat: Expr | str,
        q: Quot | Inductive | Expr | str,
    ) -> Expr:
        """Construct (Quot.lift .{u, v} A r B f compat q)."""
        raise Quot._unbound()

    @classmethod
    def ind(
        cls,
        motive: Expr | str,
        h: Expr | str,
        q: Quot | Inductive | Expr | str,
    ) -> Expr:
        """Construct (Quot.ind .{u} A r motive h q)."""
        raise Quot._unbound()

    @classmethod
    def eq(
        cls,
        left: Quot | Inductive | Expr | str,
        right: Quot | Inductive | Expr | str,
    ) -> Expr:
        """Construct (Eq (Quot A r) left right)."""
        raise Quot._unbound()

    @classmethod
    def to_expr(cls, obj: Quot | Inductive | Expr | str) -> Expr:
        """Return the underlying expression of a Quot/Inductive/Expr/str."""
        if isinstance(obj, (Quot, Inductive)):
            return obj.value
        if isinstance(obj, Expr):
            return obj
        return var(obj)

    @staticmethod
    def _extract_type_a(relation: Definition | Expr) -> Expr:
        """Extract the base type A from the equivalence relation's type definition.

        Strictly throws TypeError if type cannot be extracted (no fallback).
        """
        if isinstance(relation, Definition):
            t = relation.type
            if isinstance(t, EPi):
                return t.t
            raise TypeError(f"Definition type must be a Pi type (EPi), got {type(t)}")
        raise TypeError(
            f"Expected Definition to extract type A, got raw Expr {type(relation)}"
        )

    def __class_getitem__(cls, relation: Definition | Expr) -> type[Quot]:
        """Return a Quot class bound to the given equivalence relation."""
        rel_expr = Definition.to_expr(relation)
        type_a = Quot._extract_type_a(relation)

        @dataclass(frozen=True, init=False)
        class BoundQuot(Quot):
            REL: ClassVar[Expr] = rel_expr
            TYPE_A: ClassVar[Expr] = type_a

            def __init__(self, a: Quot | Inductive | Expr | str) -> None:
                """Construct (Quot.mk .{u} A rel a) or a named quotient variable."""
                if isinstance(a, str):
                    object.__setattr__(self, "value", var(a))
                    return
                env = type(self).env
                expr = app(
                    const_(
                        QUOT_SPEC.constructors[0][0],
                        env=env if env is not None else _current_env.get(),
                        univ_levels=(SORT_TYPE.level,),
                    ),
                    BoundQuot.TYPE_A,
                    rel_expr,
                    cls.to_expr(a),
                )
                object.__setattr__(self, "value", expr)

            @override
            @classmethod
            def type_ref(cls) -> Expr:
                """Return the type expression of the quotient type."""
                env = cls.env
                return app(
                    const_(
                        QUOT_SPEC.name,
                        env=env if env is not None else _current_env.get(),
                        univ_levels=(SORT_TYPE.level,),
                    ),
                    BoundQuot.TYPE_A,
                    rel_expr,
                )

            @override
            @classmethod
            def rel(cls) -> Expr:
                return cls.REL

            @override
            @classmethod
            def mk(cls, a: Quot | Inductive | Expr | str) -> BoundQuot:
                """Construct (Quot.mk .{u} A rel a) and wrap it in BoundQuot."""
                return cls(a)

            @override
            @classmethod
            def sound(
                cls,
                a: Quot | Inductive | Expr | str,
                b: Quot | Inductive | Expr | str,
                h: Expr | str | None = None,
            ) -> Expr:
                """Construct (Quot.sound .{u} A r a b h)."""
                env = cls.env
                fn = const_(
                    QUOT_SOUND_SPEC.name,
                    env=env if env is not None else _current_env.get(),
                    univ_levels=(SORT_TYPE.level,),
                )
                if h is None:
                    return app(
                        fn,
                        type_a,
                        rel_expr,
                        cls.to_expr(a),
                        cls.to_expr(b),
                    )
                return app(
                    fn,
                    type_a,
                    rel_expr,
                    cls.to_expr(a),
                    cls.to_expr(b),
                    h if isinstance(h, Expr) else var(h),
                )

            @override
            @classmethod
            def lift(
                cls,
                type_b: Expr | str,
                f: Definition | Expr | str,
                compat: Expr | str,
                q: Quot | Inductive | Expr | str,
            ) -> Expr:
                """Construct (Quot.lift .{u, v} A r B f compat q)."""
                env = cls.env
                f_expr = Definition.to_expr(f) if isinstance(f, Definition) else f
                return app(
                    const_(
                        QUOT_LIFT_SPEC.name,
                        env=env if env is not None else _current_env.get(),
                        univ_levels=(SORT_TYPE.level, SORT_TYPE.level),
                    ),
                    type_a,
                    rel_expr,
                    type_b,
                    f_expr,
                    compat,
                    cls.to_expr(q),
                )

            @override
            @classmethod
            def ind(
                cls,
                motive: Expr | str,
                h: Expr | str,
                q: Quot | Inductive | Expr | str,
            ) -> Expr:
                """Construct (Quot.ind .{u} A r motive h q)."""
                env = cls.env
                return app(
                    const_(
                        ind_rec_name("Quot"),
                        env=env if env is not None else _current_env.get(),
                        univ_levels=(SORT_TYPE.level,),
                    ),
                    type_a,
                    rel_expr,
                    motive,
                    h,
                    cls.to_expr(q),
                )

            @override
            @classmethod
            def eq(
                cls,
                left: Quot | Inductive | Expr | str,
                right: Quot | Inductive | Expr | str,
            ) -> Expr:
                """Construct (Eq (Quot A r) left right)."""
                env = cls.env
                return app(
                    const_(
                        EQ_SPEC.name,
                        env=env if env is not None else _current_env.get(),
                        univ_levels=(SORT_TYPE.level,),
                    ),
                    cls.type_ref(),
                    cls.to_expr(left),
                    cls.to_expr(right),
                )

        return BoundQuot
