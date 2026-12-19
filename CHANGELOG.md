# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Universe parameters now range over levels >= 1 (Type levels) only and cannot be instantiated with `Prop` (`Sort(0)`), leaning the universe system toward Coq semantics. The Pi sort rule is `Sort(0)` for a `Prop` codomain and `Sort(max(u, v))` otherwise.

### Removed

- `UnivLevel::IMax`, the `UnivLevelIMax` Python class, and the `univ_level_imax` builder. Universe-level equality/`<=` are now decided by normal-form comparison without case-splitting.
