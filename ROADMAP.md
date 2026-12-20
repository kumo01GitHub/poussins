# Roadmap

## Vision

Poussins aims to turn engineers into mathematicians.

It is not an introductory or educational tool. It is a proof assistant for
engineers: a way to prove properties of the programs they already write, in
the language they already write them in.

Proof assistants are becoming known, largely through Lean, and testing is
already a widespread engineering practice. But Lean is a high hurdle for an
engineer: a new language to learn, and the program itself has to be rewritten
in it before anything can be proved. As a programming language it is also
strongly constrained, because it is optimized for formalizing mathematics.

Poussins takes the opposite bet. The proof language is Python, embedded as a
DSL. Ideally the program can be used as it is; even where parsing and
transforming Python is needed, the distance is far shorter than porting to a
different language. In the AI era this matters for readability too: few
people can read Lean programs, while Python is readable by ordinary
engineers. AI generates, humans read Python, and the kernel guarantees.

## Architecture in one paragraph

A small Rust kernel checks proof terms (propositions as types, proofs as
programs). On top of it sit a Python core facade, a standard library of
declarations, a framework for writing proofs with tactics, and integrations.
Integrations are adapters, not the substance: the Spark integration exists as
a foothold for scaling proof search across multiple workers once neural
guidance lands, and PyTorch is one ranker backend for tactic search, not the
search itself.

## Road to 1.0.0

The following are required before 1.0.0. This section is removed when 1.0.0
is released; progress lives in the linked issues. Until 1.0.0, the CHANGELOG
is not maintained either; it starts being kept from 1.0.0.

- [ ] **Standard library renewal** — categorize the library
      (`logic/` → `arith/` → `data/` → `quot/`), give it operations and
      lemmas, not just types ([#24]), and decide how theorems are recorded
      ([#25]).
- [ ] **PyTorch integration** — neural-guided tactic search with PyTorch as
      a ranker backend over a generic proof-search layer ([#22]).
- [ ] **Tactic coverage** — the current tactic set is not enough to produce
      library lemmas at scale. Missing pieces include equality/constructor
      reasoning (`subst`, `injection`, `discriminate`, `inversion`),
      equation-carrying case splits, tactic combinators (`repeat`, `try`,
      `all_goals`, `first`), and automation (`auto`, `congruence`, `tauto`,
      and eventually `lia` / `ring` once the arithmetic library exists).
      Tracked here rather than as one issue, which would be too large to
      close; individual tactics get their own issues/PRs as they are taken
      up.
- [ ] **Test suite overhaul** — tests are to be built out as a whole, not
      patched point by point ([#19]).
- [ ] **Documentation overhaul** — the grand design (this document's vision,
      layer structure and each layer's role, where Spark/PyTorch sit) must
      be readable from the docs without being told. Today it is not.

[#19]: https://github.com/kumo01GitHub/poussins/issues/19
[#22]: https://github.com/kumo01GitHub/poussins/issues/22
[#24]: https://github.com/kumo01GitHub/poussins/issues/24
[#25]: https://github.com/kumo01GitHub/poussins/issues/25

## Beyond 1.0.0

Directions under consideration, in no committed order:

- Number systems as a staircase in `arith/`: `Int`, then `Rat`, then `Real`
  (constructed, or axiomatic as in Coq). `Float` semantics is a separate
  problem.
- Neural-network verification over a framework-generic IR (e.g. ONNX /
  `torch.export`), with PyTorch as one importer; tensor-shape safety first.
- A software-engineering preset: types, lemmas, and tactics aimed at proving
  properties of ordinary programs, bridging from Python code (parsing and
  transforming a provable subset) rather than rewriting it.
- Mutual inductive types, String literal semantics, and kernel performance
  work, as tracked in their issues.
