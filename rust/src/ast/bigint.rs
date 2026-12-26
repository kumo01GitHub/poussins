//! Arbitrary-precision payload values for `Nat` / `Int` literals.
//!
//! The default backend is `num-bigint`, so the distributed build is
//! self-contained. Building with the `gmp` Cargo feature switches
//! the backend to `rug` (GMP) for builders who prefer that
//! implementation as the arithmetic substrate; the switch is a
//! build-time choice and the distributed build does not bundle it.
//!
//! Callers use only this wrapper surface, so the backend choice
//! stays inside this module. Conversion to and from Python `int`
//! goes through the decimal string form, which both backends and
//! Python handle at any size.

use std::fmt::{self, Display};

use pyo3::prelude::*;
use pyo3::types::PyInt;

fn py_int_from_decimal<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    py.get_type::<PyInt>().call1((text,))
}

#[cfg(not(feature = "gmp"))]
type NatInner = num_bigint::BigUint;
// GMP has no separate natural type in `rug`; naturals are
// non-negative integers, which the wrapper operations maintain.
#[cfg(feature = "gmp")]
type NatInner = rug::Integer;

#[cfg(not(feature = "gmp"))]
type IntInner = num_bigint::BigInt;
#[cfg(feature = "gmp")]
type IntInner = rug::Integer;

/// Parse a non-negative decimal string digit by digit. The input
/// comes from Python `int` formatting or from our own `Display`,
/// so it is always well-formed.
fn nat_from_decimal(text: &str) -> NatInner {
    let mut value = NatInner::from(0u32);
    for digit in text.bytes() {
        value = value * NatInner::from(10u32) + NatInner::from(u32::from(digit - b'0'));
    }
    value
}

fn int_from_decimal(text: &str) -> IntInner {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut value = IntInner::from(0i32);
    for digit in digits.bytes() {
        value = value * IntInner::from(10i32) + IntInner::from(i32::from(digit - b'0'));
    }
    if negative { -value } else { value }
}

/// The payload of a `Nat` literal: an arbitrary-precision natural.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NatValue(NatInner);

impl NatValue {
    pub fn zero() -> Self {
        Self(NatInner::from(0u32))
    }

    pub fn is_zero(&self) -> bool {
        self.0 == NatInner::from(0u32)
    }

    /// The predecessor, or `None` at zero.
    pub fn pred(&self) -> Option<Self> {
        if self.is_zero() {
            None
        } else {
            Some(Self(self.0.clone() - NatInner::from(1u32)))
        }
    }

    pub fn succ(&self) -> Self {
        Self(self.0.clone() + NatInner::from(1u32))
    }

    pub fn add(&self, other: &Self) -> Self {
        Self(self.0.clone() + other.0.clone())
    }

    /// Truncated subtraction, matching the `Nat.sub` definition.
    pub fn sub(&self, other: &Self) -> Self {
        if self.0 >= other.0 {
            Self(self.0.clone() - other.0.clone())
        } else {
            Self::zero()
        }
    }

    pub fn mul(&self, other: &Self) -> Self {
        Self(self.0.clone() * other.0.clone())
    }

    /// Division matching the `Nat.div` definition: `n / 0 = n`.
    pub fn div(&self, other: &Self) -> Self {
        if other.is_zero() {
            self.clone()
        } else {
            Self(self.0.clone() / other.0.clone())
        }
    }

    /// Remainder matching the `Nat.mod` definition: `n % 0 = 0`.
    pub fn rem(&self, other: &Self) -> Self {
        if other.is_zero() {
            Self::zero()
        } else {
            Self(self.0.clone() % other.0.clone())
        }
    }

    /// The value as `u64` when it fits, for fields whose range is
    /// fixed by their own specification.
    pub fn to_u64(&self) -> Option<u64> {
        self.0.to_string().parse().ok()
    }

    /// Read a Python `int`. The caller has checked the type; a
    /// negative value is an error.
    pub fn from_py(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let text = value.str()?.to_str()?.to_owned();
        if text.starts_with('-') {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Natural number literal must be a non-negative integer.",
            ));
        }
        Ok(Self(nat_from_decimal(&text)))
    }

    pub fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py_int_from_decimal(py, &self.0.to_string())
    }
}

impl From<u64> for NatValue {
    fn from(value: u64) -> Self {
        Self(nat_from_decimal(&value.to_string()))
    }
}

impl From<usize> for NatValue {
    fn from(value: usize) -> Self {
        Self(nat_from_decimal(&value.to_string()))
    }
}

impl Display for NatValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The payload of an `Int` literal: an arbitrary-precision integer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct IntValue(IntInner);

impl IntValue {
    pub fn zero() -> Self {
        Self(IntInner::from(0i32))
    }

    pub fn is_zero(&self) -> bool {
        self.0 == IntInner::from(0i32)
    }

    pub fn is_negative(&self) -> bool {
        self.0 < IntInner::from(0i32)
    }

    pub fn add(&self, other: &Self) -> Self {
        Self(self.0.clone() + other.0.clone())
    }

    pub fn sub(&self, other: &Self) -> Self {
        Self(self.0.clone() - other.0.clone())
    }

    pub fn mul(&self, other: &Self) -> Self {
        Self(self.0.clone() * other.0.clone())
    }

    /// Floor division matching the `Int.div` definition: the
    /// quotient rounds toward negative infinity and `a / 0 = 0`.
    pub fn div_floor(&self, other: &Self) -> Self {
        if other.is_zero() {
            return Self::zero();
        }
        #[cfg(not(feature = "gmp"))]
        {
            use num_integer::Integer as _;
            Self(self.0.div_floor(&other.0))
        }
        #[cfg(feature = "gmp")]
        {
            Self(self.0.clone().div_rem_floor(other.0.clone()).0)
        }
    }

    /// Floor-division remainder matching the `Int.mod` definition:
    /// it takes the divisor's sign and `a % 0 = 0`.
    pub fn mod_floor(&self, other: &Self) -> Self {
        if other.is_zero() {
            return Self::zero();
        }
        #[cfg(not(feature = "gmp"))]
        {
            use num_integer::Integer as _;
            Self(self.0.mod_floor(&other.0))
        }
        #[cfg(feature = "gmp")]
        {
            Self(self.0.clone().div_rem_floor(other.0.clone()).1)
        }
    }

    /// The magnitude stored by the constructor form: the value
    /// itself for `Int.ofNat`, and `-(value + 1)` for
    /// `Int.negSucc`.
    pub fn constructor_magnitude(&self) -> NatValue {
        if self.is_negative() {
            let magnitude = -(self.0.clone() + IntInner::from(1i32));
            NatValue(nat_from_decimal(&magnitude.to_string()))
        } else {
            NatValue(nat_from_decimal(&self.0.to_string()))
        }
    }

    /// `Int.ofNat n` as a literal value.
    pub fn from_nat(value: &NatValue) -> Self {
        Self(int_from_decimal(&value.0.to_string()))
    }

    /// `Int.negSucc n`, meaning `-(n + 1)`, as a literal value.
    pub fn neg_succ_from_nat(value: &NatValue) -> Self {
        Self(-(int_from_decimal(&value.0.to_string()) + IntInner::from(1i32)))
    }

    /// Read a Python `int`. The caller has checked the type.
    pub fn from_py(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let text = value.str()?.to_str()?.to_owned();
        Ok(Self(int_from_decimal(&text)))
    }

    pub fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py_int_from_decimal(py, &self.0.to_string())
    }
}

impl From<i64> for IntValue {
    fn from(value: i64) -> Self {
        Self(int_from_decimal(&value.to_string()))
    }
}

impl Display for IntValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
