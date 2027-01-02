# Proof Author Guide

This guide explains how to write and run proofs with poussins.

## Who This Is For

Use this guide if you want to:

- write propositions in the Python DSL;
- prove them interactively with tactics;
- register completed theorems in an environment;
- define custom inductive types, definitions, and quotient types.

For implementation internals, see [Developer Guide](developer-guide.md).

## Recommended Reading Order

1. [Quick Start](#quick-start)
2. [First Complete Proof](#first-complete-proof)
3. [Proof Writing Workflow](#proof-writing-workflow)
4. [Tactic Playbook](#tactic-playbook)
5. [Advanced Features](#advanced-features)
6. [API Reference](#api-reference)

## Quick Start

Install from PyPI:

```bash
pip install poussins
```

Or run from repository source:

```bash
uv sync
uv run python example/example1.py
```

Run your proof file:

```bash
uv run python path/to/proofs.py
```

## First Complete Proof

Start with this minimal script:

```python
from poussins.framework import Example, Prop, create_standard_environment

env = create_standard_environment()
p = Prop("P")

ex = Example(p >> p, env)
ex.intro("hP")
ex.assumption()
ex.qed()
```

What happened:

1. `Example(p >> p, env)` created a goal `P → P`.
2. `intro("hP")` moved the premise into local context.
3. `assumption()` solved the goal from `hP`.
4. `qed()` checked and finalized the proof.

## Proof Writing Workflow

Typical authoring loop:

1. Create an environment (`create_standard_environment()`).
2. Build the statement (`Prop`, `Type`, and inductive terms).
3. Open an `Example` (for exploration) or `Theorem` (for reusable result).
4. Apply tactics until all goals close.
5. Call `qed()`.

Use `Example` when you do not want to pollute the caller environment. Use `Theorem` when you want a named declaration that later proofs can reference.

### Logging Rule for Proof Scripts

When adding logs to proof/example scripts, use Python `logging` with `%`-style
arguments, not f-strings.

```python
logger.info("Verified theorem: %s", theorem_decl)
logger.error("Proof failed: %s", err)
```

```python
# Avoid in this project:
logger.info(f"Verified theorem: {theorem_decl}")
```

## Tactic Playbook

You can call tactics as methods on `Example` / `Theorem`.
Arguments such as `via`, `type`, and `at` accept `ExprLike = Expr | Prop | Inductive | str`.

### A. Introduce and manage context

- `intro(as_)`, `intros(as_)`
- `have(as_, type_)`, `suffices(as_, type_)`
- `specialize(at, via)`, `revert(at)`, `clear(at)`
- `obtain(pattern, via)`

### B. Solve goals backward

- `apply(via)`, `exact(via)`, `refine(via)`, `assumption()`
- `constructor(index=None)`, `left()`, `right()`, `split()`
- `use(via)` / `exists(via)`

### C. Destruct and induct

- `cases(at, with_=None)`, `rcases(at, with_)`
- `induction(at)`

`cases` patterns come in two forms. Positional patterns give binder
names for every branch in constructor order, without naming the
constructors: `cases("hOr", with_=(("hQ",), ("hR",)))`, where an empty
tuple names no binders. Explicit patterns start each branch with a
constructor name and may specify only some branches:
`cases("hOr", with_=(("Or.inr", "hR"),))`. Do not mix the two forms.
An empty `rcases` pattern `()` destructures without naming any fields.

For an indexed family such as `Vector Nat 2` or `Fin 3`, `cases` and
`induction` generalize the index: branches whose constructor index cannot
equal the original index are discarded, equations that determine a branch
variable are substituted, and an equation that cannot be solved (for
example against `f b`) remains in the branch context as `heq`.
Hypotheses depending on the destructed hypothesis are presented at the
branch index.  With a non-variable index, the induction hypothesis
carries the index equation as a premise.

### D. Equality and reduction

- `reflexivity()` / `rfl()`
- `symmetry()` / `symm()`
- `transitivity(via)` / `trans(via)`
- `rewrite(via, *, at=None, on=None, symm=False)` / `rw(...)`
- `unfold(def_name, *, at=None)`
- `simpl(*, at=None, unfolding=None)`
- `dsimp(*, at=None, unfolding=None)`
- `change(via, *, at=None)`

### E. Contradiction flow

- `exfalso()`
- `contradiction()`

### Computation model behind `rfl` / `simp` / `change`

Definitional equality relies on:

- beta reduction (`(λ x, t) a`);
- zeta reduction (`let x := v in t`);
- delta unfolding (transparent definitions);
- iota reduction (recursor computation).

Important boundaries:

- alpha is not exposed as a standalone user reduction pass (binder matching is handled internally);
- eta is treated as an equality rule, not as a global WHNF normalization step.

For kernel-level semantics, see [Developer Guide](developer-guide.md).

## Worked Patterns

### Pattern 1: Conjunction introduction

Goal: prove $\forall P\ Q : \text{Prop},\ P \to Q \to P \land Q$.

```python
from poussins.framework import Example, Prop, create_standard_environment

env = create_standard_environment()
p, q = Prop("P"), Prop("Q")

ex = Example(
    Prop.forall(
        (p, q),
        p >> (q >> (p & q)),
    ),
    env,
)
ex.intros(["P", "Q", "hP", "hQ"])
ex.constructor()
ex.exact("hP")
ex.exact("hQ")
ex.qed()
```

### Pattern 2: Modus ponens with `apply`

Goal: prove $(P \to Q) \to P \to Q$.

```python
from poussins.framework import Prop, Theorem, create_standard_environment

env = create_standard_environment()
p, q = Prop("P"), Prop("Q")

mp = Theorem("mp", (p >> q) >> p >> q, env)
mp.intros(["hPQ", "hP"])
mp.apply("hPQ")
mp.exact("hP")
mp.qed()
```

After `qed()`, `mp` is registered in `env`.

### Pattern 3: Case split

Goal: prove `True -> True`.

```python
from poussins.framework import Example, Prop, create_standard_environment

env = create_standard_environment()

ex = Example(Prop.top() >> Prop.top(), env)
ex.intro("hTrue")
ex.cases("hTrue")
ex.constructor()
ex.qed()
```

### Pattern 4: Induction on `Nat`

```python
from poussins.framework import Example, Prop, create_standard_environment
from poussins.framework.standard import Nat

env = create_standard_environment()
n = Nat("n")

statement = Prop.forall((n,), Nat.eq(n, n))
ex = Example(statement, env)
ex.intro("n")
ex.induction("n")
ex.rfl()
ex.rfl()
ex.qed()
```

### Pattern 5: Quotient and definitional equality

Goal: prove that $7 \equiv 4 \pmod 3$ implies $[7] = [4]$ in $\mathbb{N}/\sim_3$.

```python
from poussins.framework import Example, Quot, create_standard_environment
from poussins.framework.standard import Eq
from poussins.framework.standard import Nat

env = create_standard_environment()
x, y = Nat("x"), Nat("y")

rel_def = Eq("NMod3", (x, y), Nat, x % Nat(3), y % Nat(3))
rel_def.declare(env)

q_four = Quot[rel_def](Nat(4))
q_seven = Quot[rel_def](Nat(7))

example = Example(Quot[rel_def].eq(q_seven, q_four), env)
example.apply(Quot[rel_def].sound(Nat(7), Nat(4)))
example.rfl()
example.qed()
```

## Advanced Features

### Quantifiers and bound variables

```python
from poussins.framework import Example, Prop, create_standard_environment
from poussins.framework.standard import Nat

env = create_standard_environment()
n = Nat("n")

statement = Prop.forall(
    (n,),
    Nat.eq(Nat.add(Nat.zero(), n), n),
)
ex = Example(statement, env)
ex.intro("n")
ex.rfl()
ex.qed()
```

### Defining a custom inductive type

You can define a custom type with `@inductive_type(spec)` and register it with `.declare(env)`.

```python
from dataclasses import dataclass
from typing import ClassVar

from poussins.core import EConst, Expr, InductiveSpec, SORT_TYPE, app, const_, pi
from poussins.framework import Example, Inductive, Prop, create_standard_environment, inductive_type

env = create_standard_environment()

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
        return cls(const_(env=env, name=cls.SPEC.constructors[cls.ZERO_IDX][0]))

    @classmethod
    def succ(cls, n: "MyNat | Expr") -> "MyNat":
        env = cls.env()
        return cls(app(const_(env=env, name=cls.SPEC.constructors[cls.SUCC_IDX][0]), cls.to_expr(n)))

MyNat.declare(env)

n = MyNat("n")
ex = Example(Prop.forall((n,), MyNat.eq(n, n)), env)
ex.intro("n")
ex.induction("n")
ex.rfl()
ex.rfl()
ex.qed()
```

## API Reference

### Import style

Prefer importing from the subpackage that owns the API. The root package `poussins` is intentionally minimal.

- Use `poussins.framework` for proof DSL objects: `Prop`, `Type`, `Example`, `Theorem` (and aliases `Lemma`, `Proposition`, `Corollary`, `Fact`, `Remark`, `Property`), `Axiom`, `Definition`, `Inductive`, `Quot`, environment creators (`create_environment`, `create_standard_environment`), and declaration helpers (`declare_axiom`, `declare_admitted`, `declare_definition`, `declare_theorem`, `declare_inductive`, `declare_quot`).
- Use `poussins.framework.inductive` for `Inductive` and `@inductive_type`.
- Use `poussins.framework.standard` for canonical built-in types and definition helpers (`Nat`, `Int`, `Float`, `Bool`, `List`, `Vector`, `Fin`, `Prod`, `Sigma`, `Sum`, `Option`, `Unit`, `Empty`, `UnicodeCodePoint`, `String`, `Eq`, `Quot`).
- Use `poussins.framework.software` for Python-semantics wrapper types (`PyBool`, `PyInt`, `PyFloat`, `PyString`). Their declarations are not in the standard environment: create the environment with `create_software_environment()` (`PyException`, `PyBool`, `PyInt`, `PyFloat`, and `PyString`, plus the standard-side declarations they depend on; it is not an extension of the standard environment) when proving about Python-semantics values.
- `PyBool` is its own declaration wrapping `Bool`: `PyBool.mk (value : Bool)`, read as a Python `bool`. Python `bool` is a subclass of `int`, so the extension of `PyInt` is the bridges: `PyBool.to_py_int(x)` is Python `int(bool)` (`True` is `1`, `False` is `0`), `PyBool.of_py_int(x)` is Python `bool(int)` (true exactly for a non-zero integer), and `PyBool.eqb_py_int(x, n)` is Python `bool == int`. `and_` / `or_` / `xor` / `not_` are the boolean operations staying inside `bool`; arithmetic on a boolean goes through `to_py_int`, as Python `int` arithmetic. `PyBool.to_bool` / `PyBool.of_bool` are the bridges to and from `Bool`.
- Use `poussins.tactics` when you want function-style tactics.
- Use `poussins.core` only when intentionally using low-level APIs.

### Framework API summary

- `create_standard_environment()`: create the standard logic environment.
- `Prop(name_or_expr)`: proposition DSL (`>>`, `&`, `|`, `~`, `Prop.top()`, `Prop.bottom()`).
- `Prop.forall(bound_vars, body)`: universal quantification.
- `Prop.exists(bound_vars, body)`: existential quantification.
- `Type(name_or_expr, [level])`: universe-level type DSL. Universe parameters range over Type levels (`>= 1`) only and cannot be instantiated with `Prop`.
- `Inductive`: base class for inductive data types.
- `Nat`: built-in natural number DSL.
- `Bool.true()` / `Bool.false()`; `Bool.and_(a, b)` / `Bool.or_(a, b)` / `Bool.not_(a)` / `Bool.xor(a, b)` with operators `& | ^` (no `__invert__`: Python `~True` is `-2`). These are the mathematical boolean operations on the two constructors, not the Python reading of `and` / `or` / `not`, which short-circuits and returns an operand.
- `Quot[relation]`: quotient type DSL.
- `UnicodeCodePoint(97)` / `UnicodeCodePoint(0x61)`: concrete code point (the `le_max` constraint proof is synthesized); `UnicodeCodePoint("c")` is a variable, `UnicodeCodePoint.from_char("a")` builds from one character, and building from a Nat expression requires `le_max=proof`.
- `String("s")`: string variable; `String.lit("hello")` (alias `String.literal("hello")`): string literal. `String.append(a, b)` (operator `+`) and `String.length(s)` (returning `Nat`; there is no `__len__`, since Python `len` must return an `int`). `String` is the base type, a coded character sequence (`List UnicodeCodePoint`, surrogates included).
- `PyString` is its own declaration wrapping `String`: `PyString.mk (value : String)`, a separate class from `String` (not a subclass), read as a Python `str`. Construction follows `String`: `PyString("s")` is a variable, `PyString.lit("abc")` / `PyString.literal("abc")` is the literal, `PyString(String.lit("abc"))` wraps a `String` value, `PyString.var("s")` a variable explicitly; display shows the wrapper, as in `PyString.mk String("abc")`. Operations: `append` (operator `+`) and `length` (returning `Nat`; no `__len__`) exist on both classes; the Python-specific operations are `get_item` / `slice` / `repeat` with operators `a[i]`, `a[start:stop:step]`, and `a * n`. Indexing and slicing return `Result PyString PyException` expressions, since Python raises: a negative index counts from the end, an out-of-range index is the `indexError` result, slice bounds clamp, and a zero slice step is the `valueError` result. Repetition with a non-positive count is the empty string. `PyString.to_string` / `PyString.of_string` are the bridges. `PyString` is not primitive, but acceleration fires underneath on the wrapped literals.
- `Nat(3)`: natural number in ordinary constructor form (usable in any environment); `Nat.lit(3)` / `Nat.literal(3)`: Nat literal (types only where `Nat` is primitive, as in the standard environment).
- Primitive `Nat` / `String` / `Int` / `Float` declarations come from naming the bundles separately from ordinary specifications: `environment(primitives=[NAT_PRIMITIVE, STRING_PRIMITIVE, INT_PRIMITIVE, FLOAT_PRIMITIVE], specs=[...])` (constants from `poussins.core`). `create_standard_environment()` already does this. `Nat.declare(env)`, `Int.declare(env)`, `Float.declare(env)`, and `UnicodeCodePoint.declare(env)` register the ordinary non-primitive declarations from their specifications; they do not enable a primitive bundle.
- `Int(3)` / `Int(-3)`: integer in ordinary constructor form (`Int.ofNat` / `Int.negSucc`); `Int.lit(-3)` / `Int.literal(-3)`: Int literal (types only where `Int` is primitive, as in the standard environment); `Int("x")`: variable. Operations: `add` / `sub` / `mul` / `div` / `mod` / `pow` (Nat exponent) / `eqb` / `leb` / `ltb` / `geb` / `gtb` / `neqb` (returning `Bool`) / `neg` / `abs` / `gcd` / `land` / `lor` / `xor` / `shift_left` / `shift_right` (Nat shift amount), with operators `+ - * // % ** & | ^ << >>` and unary `-` / `abs(...)`. `Int.abs` and `Int.gcd` return a non-negative `Int`. `Int.div` / `Int.mod` are the mathematical floor operations, with division by zero giving `0`. Conversion: `Int.of_float(x)` truncates a `Float` toward zero as an `Option Int` expression (`Option.none` for an infinity or a NaN), and `x.to_float()` converts an `Int` to binary64, nearest even, with a signed infinity when the magnitude is too large.
- `PyInt` is its own declaration wrapping the mathematical `Int`: software wraps mathematics, so `PyInt` is the inductive type `PyInt.mk (value : Int)`, a separate class from `Int` (not a subclass). The construction surface is the usual one: `PyInt(3)` / `PyInt(-3)`, `PyInt(Int(3))` / `PyInt(Int.lit(3))`, `PyInt.lit(3)` / `PyInt.literal(3)`, `PyInt("x")` a variable; display shows the wrapper, as in `PyInt.mk Int(3)`. Operations peel the wrapper, call the `Int` operation, and wrap back; where the Python reading differs, `PyInt.div` / `PyInt.mod` / `PyInt.divmod` / `PyInt.shift_left` / `PyInt.shift_right` (PyInt shift amount) carry the check in the wrapper definition, composing the mathematical `Int` operations underneath, and return a `Result PyInt PyException` expression (`PyInt.divmod` the quotient/remainder pair as `Result (Prod PyInt PyInt) PyException`), since Python raises on a zero divisor and on a negative shift count. There are no Python-semantics operations on `Int` itself. The method names carry no `py` prefix; the class name says which reading is meant. `PyInt.pow` takes a `PyInt` exponent and returns a `Result (Sum PyInt PyFloat) PyException` expression, as Python `**` does: a non-negative exponent gives the exact `PyInt` power as `Sum.inl`, a negative exponent gives the correctly rounded `PyFloat` reciprocal power (the exact rational `1 / |a| ^ |b|` rounded to binary64 nearest even, subnormal results and underflow to a signed zero included) as `Sum.inr`, and a zero base at a negative exponent gives the `PyException.zeroDivisionError` result. The remaining operations exist on both classes (`Int.add` and `PyInt.add`, and so on), each returning its own class. Conversion: `PyInt.of_float(x)` is Python `int(float)` and `x.to_float()` is Python `float(int)`, both returning a `Result` expression (an infinity and an oversized magnitude are the `overflowError` result, a NaN the `valueError` result). `PyInt.to_int` / `PyInt.of_int` are the bridges to and from `Int`; `cases` on a `PyInt` variable peels it to an `Int` variable. `PyInt` is not primitive, but acceleration fires underneath on the wrapped literals; `whnf` does not evaluate inside the constructor argument, while normalization and definitional equality do. This is the foothold for describing Python programs.
- `Float(1.5)` / `Float.lit(1.5)` / `Float.literal(1.5)`: Float literal (types only where `Float` is primitive, as in the standard environment; the constructor `Float.mk(sign, exponent, fraction)` takes the binary64 fields); `Float("x")`: variable. Operations: `add` / `sub` / `mul` / `div` / `remainder` / `reciprocal_nat` (the exact `1 / n` of a `Nat` rounded to binary64 nearest even, positive infinity at `n = 0`) / `floor` / `eqb` / `leb` / `ltb` / `geb` / `gtb` / `neqb` / `neg` / `abs`, with operators `+ - * /` and unary `-` / `abs(...)` (sign-bit flip / clear, NaN included); there is no `//` or `%` operator. `Float` is IEEE 754 binary64 pure: every operation is closed, so `Float.div` by zero gives a signed infinity (NaN for `0.0 / 0.0`); `remainder` is the IEEE remainder, exact with the quotient rounded to nearest even, and `floor` rounds toward negative infinity. There is no canonical floor division, modulo, or truncated remainder, since those are not IEEE operations; they live only on `PyFloat`. Conversion: `Float.of_int(x)` converts an `Int` to binary64, nearest even, with a signed infinity when the magnitude is too large, and `x.to_int()` truncates toward zero as an `Option Int` expression (`Option.none` for an infinity or a NaN). Definitional equality of `Float` literals is bit equality, so `Float(-0.0)` and `Float(0.0)` are distinct literals; the comparison operations are the IEEE comparisons, so every comparison with a NaN operand is false except `neqb`, which is true, and `-0.0` compares equal to `0.0`. Boolean comparisons on `Nat` and `Int` use the same `eqb` / `leb` / `ltb` / `geb` / `gtb` / `neqb` names, and `Nat` also has `pow` / `pred` / `gcd` / `land` / `lor` / `xor` / `shift_left` / `shift_right` with operators `** & | ^ << >>`.
- `PyFloat` is its own declaration wrapping the IEEE 754 binary64 `Float`: `PyFloat.mk (value : Float)`, a separate class from `Float` (not a subclass), read as a Python `float`. Construction: `PyFloat(1.5)`, `PyFloat(Float(1.5))`, `PyFloat.lit(1.5)` / `PyFloat.literal(1.5)`, `PyFloat("x")` a variable; display shows the wrapper, as in `PyFloat.mk Float(1.5)`. Shared operations peel, call the `Float` definition, and wrap back, existing on both classes (`Float.add` and `PyFloat.add`, and so on), each returning its own class. Where Python deviates from IEEE, `PyFloat.div` / `PyFloat.floor_div` / `PyFloat.mod` / `PyFloat.divmod` (operators `/ // %`) check the denominator in the wrapper definition and return `Result PyFloat PyException` (`PyFloat.divmod` the pair as `Result (Prod PyFloat PyFloat) PyException`), since Python raises `ZeroDivisionError` for a zero denominator; `floor_div` / `mod` match Python `//` / `%` exactly (the remainder takes the sign of the denominator), following the Python computation step by step over the canonical IEEE operations (the truncated remainder is recovered from `Float.remainder`), which can differ in the last bit from the exact floor or modulo rounded. Conversion: `PyFloat.of_int(x)` is Python `float(int)` and `x.to_int()` is Python `int(float)`, both returning a `Result` expression (an oversized magnitude and an infinity are the `overflowError` result, a NaN the `valueError` result). `PyFloat.to_float` / `PyFloat.of_float` are the bridges. `PyFloat` is not primitive, but acceleration fires underneath on the wrapped literals.
- `Definition` / `definitions.Eq`: definition wrappers.
- `Axiom`: accepted proposition without proof.
- `declare_inductive(env, spec)`: register custom inductive declaration.
- `declare_definition(env, spec)`: register a definition declaration.
- `declare_axiom(env, spec)`: register an axiom declaration.
- `declare_admitted(env, spec)`: register an admitted (unproven) theorem. It is stored as an `AxiomDecl` with `admitted = true`, distinguishable from an intended axiom.
- `declare_theorem(env, spec)`: register a theorem declaration. Theorems are stored as opaque `DefinitionDecl`s; there is no separate `TheoremDecl` type.
- `declare_quot(env)`: register quotient declarations.
- `Example(statement, env)`: anonymous proof in an environment copy.
- `Theorem(name, statement, env)`: named proof registered by `qed()`.
- `Theorem.admit()`: register the statement without a proof and end the session. Downstream proofs may use the name; `env.admitted_names()` lists admitted declarations and `env.assumptions(name)` reports intended axioms and admitted dependencies separately. There is no resume: complete the proof in the source and rerun. `Example.admit()` is rejected.

### Method style vs function style

Method style:

```python
th.intro("h")
```

Function style:

```python
from poussins.tactics import intro

intro(th.manager, "h")
```

## Troubleshooting

- `TacticError`: the tactic does not match the current goal shape.
- `KernelTypeError` / `KernelValueError`: the generated term/subgoals are not type-correct.
- Duplicate names in environment: a declaration name already exists.

When debugging, simplify one tactic step at a time and re-check the current goal.

---

Back to [README](../README.md).
