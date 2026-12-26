# poussins

A Python proof assistant with a small Rust kernel and an ergonomic proof DSL.

[![PyPI Version](https://img.shields.io/pypi/v/poussins)](https://pypi.org/project/poussins)
[![PyPI License](https://img.shields.io/pypi/l/poussins)](https://pypi.org/project/poussins)
[![Downloads](https://static.pepy.tech/badge/poussins/month)](https://pepy.tech/project/poussins)
[![Unit Tests](https://github.com/kumo01GitHub/poussins/actions/workflows/unit.yml/badge.svg)](https://github.com/kumo01GitHub/poussins/actions/workflows/unit.yml)
[![Lint](https://github.com/kumo01GitHub/poussins/actions/workflows/lint.yml/badge.svg)](https://github.com/kumo01GitHub/poussins/actions/workflows/lint.yml)
[![Integration Tests](https://github.com/kumo01GitHub/poussins/actions/workflows/integration.yml/badge.svg)](https://github.com/kumo01GitHub/poussins/actions/workflows/integration.yml)
[![Codacy Badge](https://app.codacy.com/project/badge/Grade/78a507954076477a9b234e1f8234e572)](https://app.codacy.com/gh/kumo01GitHub/poussins/dashboard?utm_source=gh&utm_medium=referral&utm_content=&utm_campaign=Badge_grade)

## What this project is

Poussins treats propositions as types and proofs as programs (the Curry-Howard correspondence).
In practice, that means "proving" is constructing a term whose type is the proposition, and
kernel checking is regular type checking plus definitional equality.

## Documentation map

- Vision and road to 1.0.0: [Roadmap](ROADMAP.md)
- Proof writing: [Proof Author Guide](docs/proof-author-guide.md)
- Implementation and internals: [Developer Guide](docs/developer-guide.md)
- Distributed execution overview: [Integration Docs](docs/integration/README.md)
- Spark backend details: [Spark Integration Guide](docs/integration/spark.md)

## Minimum required tools (source build / `uv run`)

When running from source with `uv`, **`uv` alone is not enough** because the extension module
is compiled from Rust:

- Python: **3.12+** (`requires-python = ">=3.12"`)
- [`uv`](https://docs.astral.sh/uv/): recent stable version
- Rust toolchain (includes `cargo` and `rustc`): **1.85+** (Rust 2024 edition)
- C toolchain for native extension builds
  - macOS: Xcode Command Line Tools
  - Linux: GCC/Clang + standard build tools
  - Windows: MSVC Build Tools

`maturin` is managed by this repository (`build-system` and dev dependency), so use `uv sync`
rather than installing it globally.

The distributed build is self-contained. If you want to build from source with GMP as the
integer arithmetic backend instead of the default, see
[Integer payload backend: optional GMP build](docs/developer-guide.md#integer-payload-backend-optional-gmp-build)
in the Developer Guide for the extra environment setup it needs.

## Quick start

### Install from PyPI

```bash
pip install poussins
```

Run the official example:

```bash
curl -L -o hilbert_s.py \
  https://raw.githubusercontent.com/kumo01GitHub/poussins/main/example/hilbert_s.py
python hilbert_s.py
```

### Run from source (recommended for contributors)

```bash
git clone https://github.com/kumo01GitHub/poussins.git
cd poussins

uv sync
uv run maturin develop
uv run python example/hilbert_s.py
```
