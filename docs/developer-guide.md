# Developer Guide

This guide explains the current Rust-core/Python-frontend architecture and how
to extend Poussins safely.

For proof writing, see [Proof Author Guide](proof-author-guide.md). For
distributed execution, see the [Integration Docs](integration/README.md).

## Local Setup

Required tools:

- Python 3.12+
- `uv` (recent stable)
- Rust toolchain with `cargo`/`rustc` 1.85+ (Rust 2024 edition)
- Native build toolchain (Xcode CLT / GCC or Clang / MSVC)

```bash
# Python setup and verification
uv sync
uv run maturin develop
uv run pytest
uv run ruff check .

# Rust verification
cargo test --manifest-path rust/Cargo.toml
cargo check --manifest-path rust/Cargo.toml
cargo clippy --manifest-path rust/Cargo.toml --all-targets
```

`uv sync` prepares the Python environment. `uv run maturin develop` compiles
`rust/` and installs the PyO3 extension module as `poussins._core`.
Re-run Maturin after Rust or `_core.pyi` changes.

## Repository Structure

```text
rust/src/
  ast/             Expression and universe types, structural operations, input rules
  builders/        Construction helpers and tuple-data conversion (builders/data/)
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

- expression and universe representations, structural operations, and the
  input rules for operating on them from Python in `ast/`;
- declaration and environment storage in `environment/` (storage only:
  restoring an environment replays elaboration and kernel registration, so
  data conversion lives in `builders/data/`, split by target);
- proof-session, goal, and snapshot state in `state/`;
- semantics in `kernel/`: type inference, reduction, definitional equality
  (including universe-level equality), and validation of semantic
  invariants such as universe parameters ranging over levels >= 1. The
  kernel is not exposed to Python directly; Python reaches it through the
  elaborator (e.g. `elaborator/calc.rs`);
- declaration elaboration and unification in `elaborator/`;
- Python classes and functions exported through PyO3 in the module
  `poussins._core`.

The public Python-facing Rust API is re-exported by
`src/poussins/core/__init__.py` and described by `src/poussins/_core.pyi`.
Changes to exported Rust classes or functions should update both the Rust
registration code and this typing surface.

## Declaration specifications and declarations

Declaration specifications (`*Spec`) name the intent of the code registering
a declaration. Declarations (`*Decl`) are the kernel's representation in the
environment. The elaborator owns the mapping between the two, so callers do
not need to know how an intent is encoded:

| Specification | Environment declaration |
|---|---|
| `AxiomSpec` | `AxiomDecl` |
| `AdmittedSpec` | `AxiomDecl` with `admitted = true` |
| `DefinitionSpec` | `DefinitionDecl`, transparent unless `is_opaque` is set |
| `TheoremSpec` | `DefinitionDecl` with `is_opaque = true` |
| `InductiveSpec` | `InductiveDecl`, plus generated constructor and recursor declarations |

There is no `TheoremDecl`. A theorem is an opaque definition: its proof term
is stored in the `DefinitionDecl`, but delta reduction does not unfold it.
Keeping `TheoremSpec` and `declare_theorem` as separate entry points means
callers state that they are registering a theorem without having to remember
the `is_opaque` encoding, including callers that bypass the framework such as
library specifications, the Spark orchestrator, and environment restore.

An admitted theorem is a statement registered without a proof, for top-down
development. It is stored as a valueless `AxiomDecl` with `admitted = true`,
so the kernel treats it exactly like an axiom while the intent stays visible:
`env.admitted_names()` lists admitted declarations, and
`env.assumptions(name)` reports the intended axioms and admitted declarations
a declaration transitively depends on, separately. Admitting ends the proof
session; there is no resume or in-place replacement with a proved theorem, so
completing an admitted proof means editing the source and rerunning. This
keeps the kernel minimal and the environment append-only.

## Mathematical and Kernel Semantics

This section defines the core semantic contract contributors should preserve.
It is the reference for "what the kernel computes" and "what it intentionally
does not compute."

### AST node roles (and why `Prim` / `Let` exist)

The kernel expression type is `Expr` with these constructors:

- `Sort`: universe-sorted types (`Prop`, `Type u`).
- `FVar`: named local/free variables used in contexts and elaboration.
- `BVar`: de Bruijn bound variables (binder-position based).
- `Const`: environment declarations (axiom/definition/constructor/recursor).
- `App`: application spine nodes.
- `Lam`: lambda abstraction terms.
- `Pi`: dependent function types.
- `Let`: local definitions (`let x := v in body`) with explicit typing.
- `Prim`: compact primitive payloads (`Nat`, `String` as a sequence of Unicode code points).
- `MVar`: metavariables (holes) used by elaboration/proof state.

`Prim` and `Let` are both intentionally retained:

- `Prim` is a compact representation to avoid materializing very large constructor
  trees (`Nat.succ (... Nat.zero)` chains and char-list strings) in hot paths,
  reducing allocation and recursion pressure.
- `Let` preserves sharing and explicit local definitions in typing/equality
  contexts (`LocalDecl.value`), and is then reduced by zeta only when needed.
  This avoids immediate term duplication during elaboration-style workflows.

### Universe levels

Universes use a unified `Sort(level)` representation:

- `Sort(0)` is `Prop` (impredicative, proof-irrelevant); `Sort(1)`, `Sort(2)`, ...
  are the predicative Type hierarchy.
- Universe parameters range over levels `>= 1` (Type levels) only and cannot be
  instantiated with `Prop`. Universe-polymorphic declarations therefore span
  Type levels only; a declaration needed at both `Prop` and `Type` requires
  separate declarations.
- Level expressions are built from `0`, parameters, `succ`, and `max` only.
  There is no `imax`: every level is either definitely `0` or definitely
  `>= 1`, so level equality and `<=` are decided by normal-form comparison
  without case-splitting on parameters.
- The Pi sort rule is impredicative for `Prop`: `Pi(x : A, B)` with
  `A : Sort(u)` and `B : Sort(v)` has sort `Sort(0)` when `v` is `0`, and
  `Sort(max(u, v))` otherwise.
- Inductive elimination follows the same split. When large elimination
  applies, elaboration generates `<name>.rec` (Type elimination, elim
  universe parameter `>= 1`) and `<name>.ind` (`Prop` elimination, elim level
  fixed to `Sort(0)`). Prop-only inductives get a single `<name>.rec`.
  Each recursor also gets derived auxiliaries: `.casesOn`/`recOn` from
  `.rec`, and `.indCasesOn`/`indRecOn` from `.ind` when it exists.
  `casesOn` is case analysis without induction hypotheses, defined by
  wrapping the recursor's minor premises to discard them; it needs a
  `Prop` variant because its elim parameter cannot be instantiated with
  `Prop`. Tactics select the recursor and auxiliary by the goal's sort.
- The elaborator owns the naming rule for these generated declarations.
  Code that must reference one without an environment (static library
  specs) uses the core name functions `rec_name`, `ind_rec_name`,
  `cases_on_name`, `rec_on_name`, `ind_cases_on_name`, and
  `ind_rec_on_name` instead of hard-coding literals such as `"Nat.rec"`.
  Where an environment is available, prefer the metadata on
  `InductiveDecl` (`recursor_names`, `cases_on_name`, `rec_on_name`,
  `ind_cases_on_name`, `ind_rec_on_name`), which also records whether
  each declaration was actually generated.

### Reduction relations and equality policy

#### Implemented in kernel WHNF reduction

Kernel WHNF reduction implements:

- **beta**: `(λ x, body) arg  ↦  body[x := arg]`
- **zeta**: `let x := v in body  ↦  body[x := v]`
- **delta**: unfold transparent definitions
- **iota**: recursor computation on constructor major premises

These are implemented in `kernel/reduction.rs` and are the computational
backbone for inference and definitional equality.

#### Implemented in definitional equality (beyond WHNF)

Definitional equality also includes:

- universe algebra normalization/equality (`max`, `succ`; universe parameters range over levels >= 1, so there is no `imax`);
- proof irrelevance (for `Prop`);
- eta-equivalence check (`Lam` vs non-`Lam`);
- primitive `Nat` equivalence with `Nat.zero` / `Nat.succ` encodings;
- primitive `String` equivalence with `List UnicodeCodePoint` constructor
  form, where `UnicodeCodePoint` is `mk (value : Nat) (le_max : Nat.le value 0x10FFFF)`
  and lone surrogates are ordinary code points, so Python `str` values
  round-trip losslessly. Encodability is a predicate on `String`, not a
  separate type. Recursor computation on a primitive string peels one
  code point at a time. The accelerated operations (`Nat.add/sub/mul/
  div/mod`, `String.append/length`) compute directly on primitive
  values, agreeing with their bundle definitions on every input
  (including `Nat.div n 0 = n` and `Nat.mod n 0 = 0`); overflow of the
  `u64` payload declines acceleration and falls back to the definition.
  Primitive typing, peeling, iota, unification, and acceleration all
  require the root/operation declaration to carry `is_prim` in the
  environment; a same-name custom declaration does not qualify, and a
  primitive value in a non-primitive environment is a kernel error.

#### Intentionally not modeled as kernel reduction steps

- **No standalone alpha-reduction pass**: binder equality is handled through
  de Bruijn/opening-based comparison in definitional equality.
- **No eta-reduction normalizer in WHNF**: eta is handled as an equality rule,
  not as a reduction rule.
- **No full normalization in the kernel WHNF engine**: WHNF is the kernel
  contract; deeper normalization is layered in elaborator utilities when needed.

### Primitive bundles and primitive logic: where they live

Primitive declarations enter an environment only as named bundles,
passed separately from ordinary specifications:

```python
from poussins.core import NAT_PRIMITIVE, STRING_PRIMITIVE, environment

env = environment(
    primitives=[NAT_PRIMITIVE, STRING_PRIMITIVE],  # "nat", "string"
    specs=[...],                                    # ordinary specs
)
```

The bundle names are plain string constants. Keeping them structurally
separate from `specs` is what lets Rust distinguish a primitive bundle
from a specification: a specification carries no primitive
information, and registering one through the ordinary declare path
(`Nat.declare(env)`, `String.declare(env)`,
`UnicodeCodePoint.declare(env)`, `declare_inductive`,
`declare_definition`) always creates a non-primitive declaration.
Only the builder registering a named bundle asks the elaborator —
through its internal, Python-unexposed prim-capable elaboration entry
points — to mark the root type and accelerated operations `is_prim`.
The elaborator does not know which declarations are primitive; the
bundle definition in builders decides, and the kernel holds the
semantics. Bundles register before `specs`, overlapping bundle
entries deduplicate, and a conflicting same-name declaration is an
error rather than an overwrite or upgrade. `List` and
`UnicodeCodePoint` are accompanying declarations in the String bundle
and are not primitive; `String` itself is a definition
(`List UnicodeCodePoint`) and is the primitive subject. Users write
`Nat(3)` and `String.lit("hello")`; there is no generic primitive
builder in the public API.

| Concern | Location |
|---|---|
| Bundle definitions (contents, which entries are `is_prim`, dedupe/conflict, bundle-name constants) | `rust/src/builders/primitive.rs` |
| Bundle specifications (held in Rust, re-exported from the Python library) | `rust/src/builders/preset/`, `src/poussins/library/nat.py`, `src/poussins/library/string.py` |
| `environment(specs=..., primitives=..., base=...)` entry point | `rust/src/builders/environment.rs` |
| Prim-capable elaboration mechanism (internal only) | `rust/src/elaborator/declaration.rs` (`elaborate_inductive_with_prim`, `elaborate_definition_with_prim`) |
| Payload type, validation, display formatting | `rust/src/ast/expr.rs` (`PrimitiveValue`, `EPrim`) |
| Expression/environment data serialization (`prim_nat` / `prim_string`, `is_prim`; legacy `lit_*` tags still read) | `rust/src/builders/data/expr.rs`, `rust/src/builders/data/environment.rs` |
| Primitive type inference (`is_prim` gate) | `rust/src/kernel/inference.rs` (`infer_prim`) |
| Definitional equality with constructor form (peeling) | `rust/src/kernel/equality.rs` (`is_nat_prim_equivalent`, `is_string_prim_equivalent`) |
| Acceleration interface and evaluators | `rust/src/kernel/primitive/prim.rs`, `rust/src/kernel/primitive/nat.rs`, `rust/src/kernel/primitive/string.rs` |
| Recursor iota peeling, synthesized `le_max` proof, acceleration dispatch in WHNF | `rust/src/kernel/reduction.rs`, `rust/src/kernel/primitive/string.rs` (`string_prim_constructor`) |
| Unification with one-step constructor form | `rust/src/elaborator/unification.rs` |
| Framework construction (`Nat(3)`, `String.lit(...)`, code-point proof synthesis) | `src/poussins/framework/inductive_types/nat.py`, `src/poussins/framework/inductive_types/string.py` |

Environment data records `is_prim` per declaration, so a restored
environment keeps its primitive declarations. That restore path trusts
the data it was given; directly editing environment data to forge
`is_prim` is outside the supported use, the same way editing any other
declaration entry is.

### Python Library Specs

`src/poussins/library/` contains Python definitions that construct Rust-backed
declaration specifications, and re-exports the `Nat` / `String` bundle
specifications held in Rust. These definitions initialize standard
environments with logic, equality, inductive types, arithmetic, and
quotient declarations.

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

## Logging

- Use Python's standard `logging` API and `%`-style lazy formatting.
- Do not use f-strings in logging calls; pass values as logger arguments.
- Poussins installs a default stdout handler only when neither the root logger
  nor the requested logger already has a handler. In that case the same handler
  is attached to `poussins.core` so bridged Rust events are visible too.
  Host-configured logging is left unchanged.
- Rust's `diagnostics::logging` bridge emits named events through the private
  `_set_log_emitter(...)` dispatcher. `setup_core_logger()` configures the
  `poussins.core` logger and installs the emitter unless disabled via
  `P_CORE_LOGGING_ENABLE` (`0`, `false`, `off`, or `no`).
- `setup_core_logger()` is invoked when `poussins.core` is initialized, so
  declaration events from standard-library registration are visible when
  `P_LOG_LEVEL=DEBUG` is set.
- This bridge intentionally has one process-global callback. Python's logging
  hierarchy owns fan-out and configuration; external consumers should attach
  logging handlers rather than replace the bridge. Separate Python processes
  and Spark workers maintain separate dispatchers.
- Detailed tactic inputs and internal state transitions use `DEBUG`.
- The goal and local context after each tactic, session lifecycle, and
  integration milestones use `INFO`; failures use `ERROR`.
- Expression, universe-level, and declaration formatting belongs to the Rust core.
  Python logging should pass objects to `%s` rather than reimplementing AST
  traversal.
- Successful kernel declaration registrations emit a `DEBUG`
  `core.kernel.declaration_registered` event (prefixed with `core.` by the
  Python emitter) with `name`, `kind`, and formatted `declaration` fields.
  This covers both `declare_*` entry points and bulk registration through
  `environment(specs=[...], primitives=[...])`.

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
# Rust checks (after editing rust/)
cargo check --manifest-path rust/Cargo.toml
cargo clippy --manifest-path rust/Cargo.toml --all-targets
cargo test --manifest-path rust/Cargo.toml

# Compile and install the Rust extension into the uv environment
uv run maturin develop

# Tests and lint
uv run pytest
uv run ruff check .

# Run proof scripts
uv run python path/to/proofs.py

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
- Run `cargo check`, `cargo clippy --all-targets`, and `cargo test` in `rust/` after Rust changes.
- Run Maturin development build after Rust changes.

---

Back to [README](../README.md).
