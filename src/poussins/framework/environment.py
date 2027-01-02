"""Environment factories."""
from contextvars import ContextVar

from ..core import (
    FLOAT_PRIMITIVE,
    INT_PRIMITIVE,
    NAT_PRIMITIVE,
    STRING_PRIMITIVE,
    Environment,
    environment,
)
from ..library import (
    AND_SPEC,
    EMPTY_SPEC,
    FALSE_SPEC,
    FIN_SPEC,
    NOT_SPEC,
    OR_SPEC,
    QUOT_LIFT_SPEC,
    QUOT_SOUND_SPEC,
    QUOT_SPEC,
    SIGMA_SPEC,
    TRUE_SPEC,
    UNIT_SPEC,
    VECTOR_SPEC,
)


class _CurrentEnv:
    """The current environment, held implicitly for framework wrappers.

    Wraps a ``ContextVar`` so that reading it before any environment
    is created explains what to do, instead of failing obscurely.
    Set when an environment is created (``create_environment`` /
    ``create_standard_environment``), and on a Spark worker when the
    broadcast environment is received and the worker environment is
    created from it. Internal: users do not touch this directly;
    framework wrappers read it when no ``env`` is passed.
    """

    def __init__(self) -> None:
        self._var: ContextVar[Environment | None] = ContextVar(
            "_current_env", default=None
        )

    def get(self) -> Environment:
        """Return the current environment, or explain that none is set."""
        env = self._var.get()
        if env is None:
            raise RuntimeError(
                "no current environment: call create_standard_environment() "
                "(or create_environment()) before using framework wrappers, "
                "or pass env= explicitly"
            )
        return env

    def set(self, env: Environment) -> None:
        """Make ``env`` the current environment in this context."""
        self._var.set(env)


_current_env = _CurrentEnv()


def create_environment() -> Environment:
    """Create an empty environment and make it the current one."""
    env = environment()
    _current_env.set(env)
    return env


def create_standard_environment() -> Environment:
    """Create a standard environment with common declarations.

    ``Nat``, ``String``, ``Int``, and ``Float`` enter as primitive
    bundles, named separately from the ordinary specifications.
    The bundles also provide ``Eq``, ``Exists``, ``Bool``,
    ``List``, ``Result``, ``PyException``, ``Option``, ``Prod``, ``Sum``,
    and the software wrappers ``PyInt``, ``PyFloat``, and
    ``PyString``. ``PyInt.pow``, which crosses from ``PyInt``
    to ``PyFloat`` at a negative exponent, accompanies the
    Float bundle, where its dependencies are complete.
    """
    env = environment(
        primitives=[
            NAT_PRIMITIVE,
            STRING_PRIMITIVE,
            INT_PRIMITIVE,
            FLOAT_PRIMITIVE,
        ],
        specs=[
            # Logic
            TRUE_SPEC,
            FALSE_SPEC,
            AND_SPEC,
            OR_SPEC,
            NOT_SPEC,
            # Empty
            EMPTY_SPEC,
            # Unit
            UNIT_SPEC,
            # Vector
            VECTOR_SPEC,
            # Finite
            FIN_SPEC,
            # Product
                    # Sigma
            SIGMA_SPEC,
            # Sum
                    # PyInt.pow crosses to PyFloat; see the docstring.
                    # Option
                    # Quotient
            QUOT_SPEC,
            QUOT_LIFT_SPEC,
            QUOT_SOUND_SPEC,
        ],
    )
    _current_env.set(env)
    return env
