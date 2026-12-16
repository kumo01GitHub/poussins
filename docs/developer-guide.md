# Developer Guide

This guide explains the current Rust-core/Python-frontend architecture and how
to extend Poussins safely.

For proof writing, see [Proof Author Guide](proof-author-guide.md). For
distributed execution, see the [Integration Docs](integration/README.md).

## Local Setup

```bash
uv sync
uv run maturin develop
uv run pytest
uv run ruff check .
```

`uv sync` prepares the Python environment. `uv run maturin develop` compiles
`rust/` and installs the PyO3 extension module as `poussins._core`.
Re-run Maturin after Rust or `_core.pyi` changes.

## Repository Structure

```text
rust/src/
  ast/             Expression, universe, and application types
  builders/        Construction and conversion helpers
  environment/     Declaration and environment storage
  elaborator/      Proof operations, declarations, and unification
  kernel/          Type inference, reduction, equality, and validation
  state/           Goals, snapshots, and proof-session history
  error/           Rust-backed core error types

src/poussins/
  _core.pyi        Public typing surface for the extension
  core/            Re-export of the PyO3 extension
  library/         Specifications for standard declarations
  tactics/         Functional tactics over ProofManager
  framework/       Python DSL and proof objects
  errors/          Python-facing exception hierarchy
  integration/     Optional distributed execution code
  utils/           Shared utilities

example/           Executable examples
tests/             Unit and regression tests
```

## System Architecture

The implementation is in transition: proof-critical data structures and kernel
operations are Rust-backed, while the user-facing DSL and optional integrations
remain in Python. Contributors should follow the ownership boundary below rather
than adding new proof logic to the Python frontend.

```mermaid
flowchart LR
    Rust[Rust core: AST, kernel, environment, proof state] --> Core[poussins.core / _core]
    Library[poussins.library: standard specs] --> Core
    Core --> Tactics[poussins.tactics]
    Core --> Framework[poussins.framework]
    Library --> Framework
    Tactics --> Framework
    Framework --> Spark[poussins.integration.spark]
```

### Migration and Ownership Rules

- Rust owns expressions, universe levels, declarations, environments, proof
  goals, snapshots, session history, type checking, reduction, unification,
  elaboration, and kernel validation.
- Python owns proof-authoring wrappers, standard library specifications,
  method-style tactics, logging, errors, and distributed integrations.
- `src/poussins/core/__init__.py` is only a compatibility and import facade.
  Keep implementation logic in `rust/src/`.
- `src/poussins/library/` builds specifications passed to the Rust core.
  It does not reimplement kernel operations.
- `src/poussins/tactics/` orchestrates tactics through `ProofManager`; it must
  not mutate Rust-managed snapshots or metavariable state directly.
- `src/poussins/framework/` converts user-facing objects to Rust expressions
  and exposes proof sessions. It must not become a second proof-state owner.

### Rust Core

The Rust crate in `rust/` owns the implementation-critical proof state:

- expression and universe representations in `ast/`;
- declaration and environment storage in `environment/`;
- proof-session, goal, and snapshot state in `state/`;
- type inference, reduction, definitional equality, and validation in `kernel/`;
- declaration elaboration and unification in `elaborator/`;
- Python classes and functions exported through PyO3 in the module
  `poussins._core`.

The public Python-facing Rust API is re-exported by
`src/poussins/core/__init__.py` and described by `src/poussins/_core.pyi`.
Changes to exported Rust classes or functions should update both the Rust
registration code and this typing surface.

### Python Library Specs

`src/poussins/library/` contains Python definitions that construct Rust-backed
declaration specifications. These definitions initialize standard environments
with logic, equality, inductive types, arithmetic, and quotient declarations.

Add new standard library declarations beside the relevant module and re-export
their specification constants from `src/poussins/library/__init__.py`.
`create_standard_environment()` in `src/poussins/framework/environment.py`
must explicitly include any declaration that should be present by default.

### Python Framework

`src/poussins/framework/` contains the user-facing DSL:

- `Prop` and `Type` wrap Rust expressions;
- `Example` and `Theorem` create Rust `ProofManager` sessions;
- `TacticMixin` exposes method-style tactic calls;
- `Inductive`, `Quot`, `Axiom`, and `Definition` provide declaration wrappers;
- `inductive_types/` and `definitions/` contain built-in DSL wrappers.

The framework should convert DSL objects to Rust expressions, but it should not
own proof-state mutation or kernel validation. Proof state belongs to
`ProofManager` and the Rust core.

### Tactics

`src/poussins/tactics/` contains functional tactics. A tactic receives a
`ProofManager`, inspects the current goal, and calls manager operations:

- `close_goal()`;
- `refine_goal()`;
- `change_goal()`;
- `change_hypothesis()`;
- `undo()`.

Tactics should raise domain-specific Python exceptions and leave proof-state
ownership to `ProofManager`. Method-style wrappers belong in
`TacticMixin` and should be exported from `src/poussins/tactics/__init__.py`.

## End-to-End Proof Flow

1. A proof object converts a `Prop`, `Type`, or low-level `Expr` to an expression.
2. `ProofManager` is created in the Rust core with the environment.
3. `TacticMixin` converts user arguments to expressions and calls a functional
   tactic.
4. The tactic asks `ProofManager` to close or refine goals.
5. The Rust kernel infers types, reduces expressions, and checks definitional
   equality.
6. `Theorem.qed()` extracts the proof term and registers an opaque theorem.
7. `Example.qed()` verifies through an environment copy and does not pollute
   the caller's environment.

## Rust/Python Boundary

The public low-level module is `poussins.core`, not old `poussins.ast`,
`poussins.environment`, or `poussins.kernel` modules. `poussins.core` re-exports:

- expressions and universe types;
- expression builders and operations;
- `Environment`, declarations, and declaration specifications;
- `ProofManager`, `Goal`, and local proof context;
- kernel operations such as `infer`, `normalize`, `whnf`, `is_def_eq`, and
  `rewrite_def_eq`;
- core error types.

Prefer `poussins.framework` for normal proof-authoring code. Use
`poussins.core` when extending the frontend or implementing a custom integration.

Example:

```python
from poussins.core import (
    EConst,
    Expr,
    InductiveSpec,
    SORT_TYPE,
    app,
    pi,
)

my_nat_type = EConst("MyNat", ())
my_nat_spec = InductiveSpec(
    name="MyNat",
    ty=SORT_TYPE,
    constructors=(
        ("MyNat.zero", my_nat_type),
        ("MyNat.succ", pi((("n", my_nat_type),), my_nat_type)),
    ),
)
```

## Adding a Tactic

1. Implement the functional tactic in `src/poussins/tactics/<name>.py`.
2. Export it from `src/poussins/tactics/__init__.py`.
3. Add a method-style wrapper to
   `src/poussins/framework/tactic_mixin.py`.
4. Convert user-facing `ExprLike` values only in the wrapper or with existing
   helpers.
5. Add focused positive and negative tests under `tests/`.
6. Run `uv run maturin develop` if the Rust API changed.

Keep tactics narrow. Do not mutate Rust `Snapshot`, goal lists, or metavariable
tables directly.

## Adding an Inductive Type

1. Define an `InductiveSpec` using `poussins.core`.
2. Decorate an `Inductive` subclass with `@inductive_type(spec=...)`.
3. Define constructors that call `cls.declare(env)` and construct wrapped
   expressions.
4. For a built-in type, add the specification under `src/poussins/library/`,
   the wrapper under `src/poussins/framework/inductive_types/`, and re-export
   both public surfaces.
5. Add it to `create_standard_environment()` only when it should be built in.
6. Test construction, `cases`, `induction`, reduction, and registration.

```python
from dataclasses import dataclass
from typing import ClassVar

from poussins.core import EConst, InductiveSpec, SORT_TYPE, app, const_, pi
from poussins.framework import (
    Inductive,
    create_standard_environment,
    inductive_type,
)

my_nat_type = EConst("MyNat", ())
my_nat_spec = InductiveSpec(
    name="MyNat",
    ty=SORT_TYPE,
    constructors=(
        ("MyNat.zero", my_nat_type),
        ("MyNat.succ", pi((("n", my_nat_type),), my_nat_type)),
    ),
)

@dataclass(frozen=True, init=False)
@inductive_type(spec=my_nat_spec)
class MyNat(Inductive):
    ZERO_IDX: ClassVar[int] = 0
    SUCC_IDX: ClassVar[int] = 1

    @classmethod
    def zero(cls) -> "MyNat":
        env = cls.env()
        return cls(const_(name=cls.constructor_name(cls.ZERO_IDX), env=env))

env = create_standard_environment()
MyNat.declare(env)
```

The example constructor above is illustrative; use `poussins.core.const_`
and `app` for the exact expression-building signature.

## Public Import Policy

- `poussins.framework`: proof-authoring DSL and environment factories.
- `poussins.framework.inductive_types`: built-in inductive wrappers.
- `poussins.framework.definitions`: predefined definition wrappers.
- `poussins.framework.inductive`: base `Inductive` and `@inductive_type`.
- `poussins.tactics`: functional tactics.
- `poussins.core`: Rust-backed low-level expressions and kernel APIs.
- `poussins.library`: standard declaration specifications.
- `poussins.integration.spark`: optional Spark integration.

The root `poussins` package is intentionally minimal.

## Commands

```bash
# Compile and install the Rust extension into the uv environment
uv run maturin develop

# Run proof scripts
uv run python path/to/proofs.py

# Tests and lint
uv run pytest
uv run ruff check .

# Build and publish
uv build
uv publish
```

## Quality Checklist

- Run Maturin development build after Rust changes.
- Add tests for Rust bindings and Python behavior when crossing the boundary.
- Add positive and negative tactic tests.
- Keep `_core.pyi` aligned with exported Rust symbols.
- Verify examples with `uv run python example/...`.
- Run `uv run pytest` and `uv run ruff check .`.

---

Back to [README](../README.md).
