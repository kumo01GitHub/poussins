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

### AST node roles (and why `Lit` / `Let` exist)

The kernel expression type is `Expr` with these constructors:

- `Sort`: universe-sorted types (`Prop`, `Type u`).
- `FVar`: named local/free variables used in contexts and elaboration.
- `BVar`: de Bruijn bound variables (binder-position based).
- `Const`: environment declarations (axiom/definition/constructor/recursor).
- `App`: application spine nodes.
- `Lam`: lambda abstraction terms.
- `Pi`: dependent function types.
- `Let`: local definitions (`let x := v in body`) with explicit typing.
- `Lit`: compact literal payloads of primitive types (a `String` payload is a sequence of Unicode code points; a `Float` payload is the binary64 bit pattern, so definitional equality of `Float` literals is bit equality).
- `MVar`: metavariables (holes) used by elaboration/proof state.

`Lit` and `Let` are both intentionally retained:

- `Lit` is a compact representation to avoid materializing very large constructor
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
- `Nat` literal equivalence with `Nat.zero` / `Nat.succ` encodings;
- `Int` literal equivalence with `Int.ofNat` / `Int.negSucc`
  constructor form (`Int.negSucc n` means `-(n + 1)`);
- `String` literal equivalence with `List UnicodeCodePoint` constructor
  form, where `UnicodeCodePoint` is `mk (value : Nat) (le_max : Nat.le value 0x10FFFF)`
  and lone surrogates are ordinary code points, so Python `str` values
  round-trip losslessly. Encodability is a predicate on `String`, not a
  separate type. Recursor computation on a string literal peels one
  code point at a time. Primitive operations live only on the
  canonical side (mathematics, IEEE 754, Unicode): the accelerated
  operations (the `Nat` and `Int` arithmetic, power, bitwise,
  shift, and Boolean comparison operations, `String.append/length`,
  and the `Float` arithmetic, IEEE remainder, floor,
  reciprocal of a `Nat`, and Boolean comparison operations,
  and the `Float.ofInt` / `Int.ofFloat` conversions) compute
  directly on literals, agreeing with their bundle definitions on
  every input (including `Nat.div n 0 = n`, `Nat.mod n 0 = 0`,
  floor division for `Int.div` / `Int.mod` with a zero denominator
  giving `0`, and `Float.div` giving a signed infinity (NaN for
  `0.0 / 0.0`), `Float.remainder` the IEEE remainder (exact,
  quotient rounded to nearest even), and `Float.ofInt`
  converting an integer to binary64 with a signed infinity
  when the magnitude is too large and `Int.ofFloat`
  truncating toward zero as an `Option Int` (`Option.none`
  for an infinity or a NaN), all closed as IEEE 754
  specifies; there is no canonical floor division, modulo,
  or truncated remainder, since those are not IEEE
  operations. Boolean
  comparisons on the numeric
  types carry a `b` suffix (`eqb` / `leb` / `ltb` / `geb` / `gtb` /
  `neqb`), with `Float`
  comparisons being the IEEE comparisons, so every comparison with a NaN
  operand is false except `neqb`, which is true, and `-0.0`
  compares equal to `0.0`, while
  definitional equality of literals stays bit equality; `Int`
  bitwise operations follow the infinite two's-complement
  convention, and `Int.pow` / `Int.shiftLeft` / `Int.shiftRight`
  take a `Nat` exponent / shift amount; there are no
  Python-semantics operations on `Int`, and no power with a
  negative exponent on `Int` itself, since Python `**` then
  returns a `float` (that reading is `PyInt.pow`, below);
  `Nat.pred`, `Nat.gcd` / `Int.gcd` (non-negative, `gcd 0 0 = 0`),
  and `Int.neg` / `Int.abs` / `Float.neg` / `Float.abs` are
  accelerated likewise). `Bool.and` / `Bool.or` / `Bool.not` /
  `Bool.xor` are ordinary definitions accompanying the `Nat`
  bundle, not primitive, computing by iota reduction on the
  constructors; they are the mathematical boolean operations,
  not the Python short-circuit reading.
  Integer literal payloads are arbitrary precision, matching
  Python `int`, so acceleration has no range fallback, and the
  power and left-shift operations have no result-size cap: a
  huge result is materialized as computed. Evaluators return an
  expression, not only a literal. The Python readings on `PyInt` /
  `PyFloat` / `PyString` are ordinary definitions composing the
  canonical operations, so their acceleration fires through the
  unfolding on the operations underneath.
  Literal typing, peeling, iota, unification, and acceleration all
  require the root/operation declaration to carry `is_prim` in the
  environment; a same-name custom declaration does not qualify, and a
  literal in a non-primitive environment is a kernel error.

#### Intentionally not modeled as kernel reduction steps

- **No standalone alpha-reduction pass**: binder equality is handled through
  de Bruijn/opening-based comparison in definitional equality.
- **No eta-reduction normalizer in WHNF**: eta is handled as an equality rule,
  not as a reduction rule.
- **No full normalization in the kernel WHNF engine**: WHNF is the kernel
  contract; deeper normalization is layered in elaborator utilities when needed.

### Primitive bundles and literals: where they live

The type/declaration side is primitive; the value written with it is a
literal (`Nat.lit(10)`, `String.lit("hello")`; the core builder
designates the type explicitly with no inference from the Python
value: `lit(10, as_="Nat")`, `lit(-3, as_="Int")`,
`lit("hello", as_="String")`, `lit(1.5, as_="Float")`). Primitive
declarations enter an environment only as named bundles, passed
separately from ordinary specifications when the environment is built:

```python
env = environment(primitives=[NAT_PRIMITIVE, STRING_PRIMITIVE], specs=[...])
```

A specification carries no primitive information, so the ordinary
declare path always creates a non-primitive declaration; only the
builder registering a named bundle passes the elaborator's internal
`is_prim` flag (never exposed to Python; the Python declare entry
points fix it to `false`) to mark the root type and accelerated
operations `is_prim`. Bundles register before `specs`,
overlapping entries deduplicate, and a conflicting same-name
declaration is an error. The String bundle depends on the Nat
bundle: naming `STRING_PRIMITIVE` also brings the whole Int bundle
(and with it the Nat bundle) in as primitive.
`List`, `UnicodeCodePoint`, and `Option` accompany the String
bundle without being primitive;
`String` itself, a definition, is the primitive subject. The `Int` bundle (`INT_PRIMITIVE`) and the
`Float` bundle (`FLOAT_PRIMITIVE`) are part of the standard
environment, alongside the `Nat` and `String` bundles; they also
bring the `Nat` / `String` declarations they depend on.
`Prod`, `Sum`, and `Result`, general pair, disjoint-union, and
success/failure types, are defined in the Python library
(`src/poussins/library/prod.py`, `src/poussins/library/sum.py`,
`src/poussins/library/result.py`) and enter the standard
environment as ordinary specifications; they are not presets
and not primitive.
Software wraps the base type: `PyBool`, `PyInt`, `PyFloat`, and `PyString`
are their own inductive declarations, `PyInt.mk (value : Int)`,
`PyFloat.mk (value : Float)`, and `PyString.mk (value : String)`,
wrapping the mathematical `Int`, the IEEE 754 binary64 `Float`,
and the coded-character-sequence `String` rather than reading the
same declaration two ways.
Splitting only the operations would tangle the dependency
reading needed for software correspondence, so the declaration
itself is split. Primitive declarations live only on the
canonical side (mathematics, IEEE 754, Unicode); there are no
`py`-prefixed operations on the mathematical types, and the
wrapper operations are ordinary definitions composing the
canonical operations. The wrappers are not presets and not part
of the bundles or the standard environment: their specifications
are defined in the Python library
(`src/poussins/library/py_bool.py`, `py_int.py`, `py_float.py`, `py_string.py`,
and `py_exception.py`) and enter the software environment
(`create_software_environment()`, the Python-semantics
declarations plus the standard-side declarations they depend
on, not an extension of the standard environment) as ordinary, non-primitive
declarations; every wrapper operation peels,
calls the base operation, and wraps the result back. Where the
Python reading differs, the wrapper definition carries the
deviation, composing the canonical operations underneath:
the zero-denominator and negative-shift checks in `PyInt.div` /
`PyInt.mod` / `PyInt.divmod` / `PyInt.shiftLeft` /
`PyInt.shiftRight` over `Int.div` / `Int.mod` /
`Int.shiftLeft` / `Int.shiftRight` (`PyInt.divmod` returns the
quotient/remainder pair as `Result (Prod PyInt PyInt)
PyException`; `Prod` enters the software environment as an
ordinary specification from the Python library), the
negative-exponent crossing in `PyInt.pow`
(`Result (Sum PyInt PyFloat) PyException`: the exact `PyInt`
power at a non-negative exponent, the exact reciprocal power
rounded to binary64 nearest even at a negative exponent,
composed from `Nat.pow`, `Float.reciprocalNat`, and
`Float.neg`, with no general `Float` power;
`Float.reciprocalNat` is a new canonical primitive operation
because unfolding the reference model's rounding stage on a
literal denominator recurses past the kernel WHNF depth
limit in the subnormal range, and its evaluator mirrors its
definition (the rounding stage at scale one) on every input;
because `PyInt.pow` needs `Sum`
and the `Float` declarations, it is registered after them in
the software environment, where its dependencies are complete), the
zero-denominator check in `PyFloat.div` / `PyFloat.floorDiv` /
`PyFloat.mod` / `PyFloat.divmod` (the pair as
`Result (Prod PyFloat PyFloat) PyException`) (floor division and modulo following the Python
computation step by step over `Float.remainder` (from which
the truncated remainder is recovered) / `Float.div` /
`Float.sub` / `Float.add` / `Float.floor`, which can differ
in the last bit from the exact floor or modulo rounded), the
conversion checks in `PyFloat.ofInt` / `PyInt.ofFloat` over
`Float.ofInt` / `Int.ofFloat` (an oversized magnitude and an
infinity are the `overflowError` result, a NaN the
`valueError` result), and
indexing / slicing / repetition on `PyString`
(`PyString.getItem` / `PyString.slice` return
`Result PyString PyException`). Acceleration still fires underneath:
unfolding and peeling reach the primitive operations on the
wrapped literals, so normalization and definitional equality
accelerate, although `whnf` does not evaluate inside the
constructor argument. The framework classes
(`src/poussins/framework/standard/int.py`, `software/py_int.py`,
`standard/float.py`, `software/py_float.py`, `standard/string.py`, and
`software/py_string.py`) are
separate classes, not subclasses; the construction surface is the
usual one (`PyInt(3)`, `PyInt(Int(3))`, `PyInt.lit(3)`,
`PyString("s")` a variable, `PyString.lit("abc")` the literal),
and display shows the wrapper, as in
`PyInt.mk Int(3)`. `PyInt.toInt` / `PyInt.ofInt`,
`PyFloat.toFloat` / `PyFloat.ofFloat`, and
`PyString.toString` / `PyString.ofString` are the bridges.
`Float` is IEEE 754 binary64 pure: its preset
specifications are the reference model (the binary64 fields as an
inductive type, arithmetic computed exactly and rounded to nearest
even, a NaN result canonicalized to a quiet NaN with the sign of the
first NaN operand), and the accelerated evaluators agree with those
definitions.

| Concern | Location |
|---|---|
| Bundle definitions | `rust/src/builders/primitive/` (one file per bundle) |
| Bundle registration into an environment | `rust/src/builders/environment.rs` |
| Bundle specifications (Rust `LazyLock` statics only, re-exported from the Python library) | `rust/src/builders/preset/`, `src/poussins/library/equality.py`, `src/poussins/library/logic.py`, `src/poussins/library/list.py`, `src/poussins/library/nat.py`, `src/poussins/library/string.py`, `src/poussins/library/int.py`, `src/poussins/library/bool.py`, `src/poussins/library/float.py` |
| Python-defined specifications (`Result`, `PyException`, `PyBool`, `PyInt`, `PyFloat`, `PyString`) | `src/poussins/library/result.py`, `src/poussins/library/py_exception.py`, `src/poussins/library/py_bool.py`, `src/poussins/library/py_int.py`, `src/poussins/library/py_float.py`, `src/poussins/library/py_string.py` |
| Expression-construction helpers for those specifications | `rust/src/builders/expr.rs` (`spec_expr`) |
| Literal payload (`Literal`, `ELit`), `lit()` builder | `rust/src/ast/expr.rs`, `rust/src/builders/expr.rs` |
| Arbitrary-precision integer payload values | `rust/src/ast/bigint.rs` |
| Acceleration interface and evaluators | `rust/src/kernel/primitive/` |
| Literal typing / peeling / iota, gated on `is_prim` | `rust/src/kernel/primitive/` (per-kind logic), called from `rust/src/kernel/inference.rs`, `rust/src/kernel/equality.rs`, `rust/src/kernel/reduction.rs` without knowing literal kinds |
| Data serialization (literal tags, `is_prim`) | `rust/src/builders/data/` |

Environment data records `is_prim`, so a restored environment keeps
its primitive declarations. Directly editing environment data to
forge `is_prim` is outside the supported use.

#### Integer payload backend: optional GMP build

The integer payload backend is `num-bigint` by default, so the
distributed build is self-contained and no user-side GMP
installation is required. A proof author who wants GMP as the
arithmetic substrate can instead build from source with the `gmp`
Cargo feature, which switches the backend to GMP through `rug`.
The switch is build-time only; the distributed build does not
enable it and does not bundle GMP.

Building with the `gmp` feature requires, on top of the usual
source-build tools (Python, `uv`, the Rust toolchain, and a C
toolchain):

- `m4`, used by the GMP/MPFR source build that `gmp-mpfr-sys`
  runs as part of the Cargo build
- a C compiler and the standard build tools for that source
  build (the same C toolchain as the native extension build)

No system GMP or MPFR installation is needed: the build compiles
GMP and MPFR from source. The build command is:

```bash
uv run maturin develop --no-default-features --features gmp
```

### Python Library Specs

`src/poussins/library/` contains Python definitions that construct
declaration specifications, and re-exports the preset specifications
(`Eq`, `Exists`, `List`, and the `Nat` / `String` / `Int` / `Float`
bundles) held in Rust. `Prod`, `Sum`, `Result`, and the Python-semantics
declarations (`PyException`, `PyInt`, `PyFloat`, `PyString`) are
defined in Python here, not held in Rust. These definitions
initialize standard environments with logic, equality, inductive
types, arithmetic, and quotient declarations; the software
environment includes the Python-semantics declarations and
the standard-side declarations they depend on, not the whole
standard environment.

Add new standard library declarations beside the relevant module and re-export
their specification constants from `src/poussins/library/__init__.py`.
`create_standard_environment()` in `src/poussins/framework/environment.py`
must explicitly include any declaration that should be present by default;
Python-semantics declarations go in `create_software_environment()`.

### Python Framework

`src/poussins/framework/` contains the user-facing DSL:

- `Prop` and `Type` wrap Rust expressions;
- `Example` and `Theorem` create Rust `ProofManager` sessions;
- `TacticMixin` exposes method-style tactic calls;
- `Inductive`, `Quot`, `Axiom`, and `Definition` provide declaration wrappers;
- `standard/` contains canonical built-in DSL wrappers;
  `software/` contains the Python-semantics wrappers (`PyInt`, `PyFloat`,
  `PyString`) that wrap them.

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

One tactic execution is one transaction. The `log_tactic` decorator on
`TacticMixin` methods opens a transaction node on the `ProofManager` before
the tactic runs, commits it on success, and rolls it back on any exception.
A transaction node holds a working snapshot that is not on the proof
history: transitions inside the tactic rewrite only that working snapshot,
however many manager transitions the tactic performs internally (for
example `obtain` runs `have`, `exact`, and `rcases`). Commit appends the
final state as one history entry, one `undo()` reverts the whole
tactic, and a tactic that fails midway discards its node, leaving the proof
state exactly as it was. Nested tactic method calls branch child nodes off
the current node: an inner commit folds into the parent node's working
snapshot, an inner failure rolls back only the inner segment if the outer
tactic catches it, and the outermost commit still appends one history
entry. A tactic that performs no transition appends no history entry, so an
`undo()` right after it reverts the previous tactic instead.
`undo()` reverts committed history only, so open transaction nodes do not
block it; branches based on the reverted line become invalid and are
pruned, descendants included, at that undo.
Spark plan execution dispatches to the
same `TacticMixin` methods, so each planned tactic is one transaction there
as well.

The session owns a tree of transaction nodes. `begin()` returns a
transaction id and moves the manager handle into the new node. Called
without arguments it branches a root node from the current history state;
called with `parent_transaction_id` it duplicates the parent line,
starting the child from a copy of the parent's working snapshot. Parallel
transactions may begin freely — there is no double-begin rejection — and
conflict is detected at `commit(transaction_id)` with optimistic
concurrency: if the parent line (the history for a root node) has advanced
since the node branched, the commit is rejected and the node discarded.
`rollback(transaction_id)` discards the node. A node may close while
children are still open; those children's parent line is then gone, so
they are invalid and are pruned, descendants included, at the next commit
or undo — abandoned clones are collected there. Operating through a
handle left in a pruned node raises `ElaborationStateError`, naming the
transaction id and the reason. Transaction failures are elaboration
errors, not kernel errors: the hierarchy is `CoreError` ->
`ElaborationError` -> `ElaborationStateError` / `ElaborationValueError`,
beside `KernelError` and `BuilderError`. Which layer judged the failure
decides the name. A failure the kernel judges (type inference, definitional
equality) is only wrapped by the elaborator: it surfaces as the parent
`ElaborationError` itself, with no State/Value child, and the original
`KernelError` chained as `__cause__` so the traceback keeps both.
Failures the elaborator judges itself split
by what is wrong: `ElaborationStateError` when the proof state does not
allow the operation (no active goal, subgoal already registered, cyclic
or unknown goal/metavariable assignments, undoing
beyond the initial state, extracting a proof term before the proof is
complete, transaction conflicts), and `ElaborationValueError` when a
supplied value is invalid (metavariables where none may appear, subgoal
mismatch, out-of-scope free variables, a non-sort where a type is
required, and unification failure judged as a type mismatch, since
unification returns a boolean and the elaborator turns it into an error).
The state layer itself never raises Python exceptions: `Session` returns
a domain error in `Result`, the elaborator (`engine`, `calc`,
`unification`) returns its domain `ElaborationError` alone, wrapping
kernel-judged failures unchanged inside it, and environment assembly in
the builder returns its domain `BuilderError`, wrapping elaborator- and
kernel-judged failures unchanged inside it (the builder's own judgments,
such as a primitive bundle conflict or an unknown bundle name, surface
directly as `BuilderError` with no cause). Internal Rust code never
returns `PyResult`; conversion into Python exceptions happens only at
the public-entry / error-handler boundary, chaining a wrapped failure
as `__cause__`.
Lock poisoning inside the manager surfaces as `ElaborationStateError`,
like other invalid proof-manager state. Error names correspond across
layers, with the Python exception name as the canonical form: the Rust
`ErrorCategory` variants are exactly the Python exception class names
(`KernelTypeError`, `KernelStateError`, `KernelValueError`,
`ElaborationError`, `ElaborationStateError`, `ElaborationValueError`,
`BuilderError`), each domain variant's machine-readable `code` is the
snake_case form of the variant name (for example variant
`KernelValueError` has code `kernel_value_error`, variant
`InvalidProofState` has code `invalid_proof_state`), and generic
variants are named after their category rather than carrying a separate
name. The one deliberate exception is
argument conversion at the Python boundary (`LocalDecl` extraction),
where a malformed tuple is a builtin `ValueError` and a wrong argument
type is a builtin `TypeError`, following Python convention. Abandoned
branches therefore block neither `undo()` nor a parent close. Each node
records its
owning thread, and transitions or commit/rollback from another thread are
rejected. A `ProofManager` is a handle onto the shared session, and
`manager.clone()` is the low-level mechanism underneath parallel trial:
it shares the session but branches a child node off the handle's current
line, duplicating only the working snapshot, so each handle owns its own
branch, no two handles share a working snapshot, and history and
environment are shared rather than multiplied per trial. A clone's
rollback discards only its branch, its commit folds only its branch into
the parent line, and the first commit wins while later conflicting
commits are rejected. A handle binds to the first thread that mutates
through it; mutating through the same handle from another thread is
rejected. This is not the user-facing parallel-execution surface: users
touch `Theorem` (`TacticMixin`), which holds exactly one manager, so the
parallel etiquette belongs on the Theorem side and is deferred to issue
#74, to be settled with the PyTorch integration (#22). The session-level
mechanism here is the foundation for that surface. Manual `begin` use
must keep and pass the transaction id to `commit`/`rollback`.

Direct `ProofManager` calls outside a transaction keep the low-level
behaviour: each mutating call (`close_goal`, `refine_goal`, `change_goal`,
`change_hypothesis`) appends its own history entry — which advances the
history line, so root transactions branched earlier conflict at commit —
and calling the functional tactics in `src/poussins/tactics/` directly with
a manager bypasses the transaction boundary. Composite tactics should
therefore be written as compositions of existing tactics and exposed
through a `TacticMixin` method, rather than relying on per-call history
entries.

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
   the wrapper under `src/poussins/framework/standard/` (or
   `src/poussins/framework/software/` for a Python-semantics wrapper), and
   re-export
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
- `poussins.framework.standard`: canonical built-in type and definition wrappers.
- `poussins.framework.software`: Python-semantics wrapper types.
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
