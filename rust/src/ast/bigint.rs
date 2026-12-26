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
//! goes through the magnitude byte form, which both backends and
//! Python handle at any size. The decimal string form is not used
//! at that boundary: Python caps int/string conversion at 4300
//! digits by default, which would reintroduce a size limit.

use std::fmt::{self, Display};

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyInt};

#[cfg(not(any(feature = "gmp", feature = "num-bigint-backend")))]
compile_error!(
    "no arbitrary-precision backend selected: enable the default      features (num-bigint) or the `gmp` feature"
);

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

/// Name of the arbitrary-precision backend this build uses, for
/// debug logging. The choice is fixed at build time.
#[cfg(not(feature = "gmp"))]
pub(crate) const BACKEND_NAME: &str = "num-bigint";
#[cfg(feature = "gmp")]
pub(crate) const BACKEND_NAME: &str = "gmp";

/// Magnitude bytes (big-endian, no sign) of a natural value.
fn nat_to_bytes(value: &NatInner) -> Vec<u8> {
    #[cfg(not(feature = "gmp"))]
    {
        value.to_bytes_be()
    }
    #[cfg(feature = "gmp")]
    {
        value.to_digits::<u8>(rug::integer::Order::Msf)
    }
}

fn nat_from_bytes(bytes: &[u8]) -> NatInner {
    #[cfg(not(feature = "gmp"))]
    {
        num_bigint::BigUint::from_bytes_be(bytes)
    }
    #[cfg(feature = "gmp")]
    {
        rug::Integer::from_digits(bytes, rug::integer::Order::Msf)
    }
}

/// Sign and magnitude bytes (big-endian) of an integer value.
/// Zero is reported as non-negative with empty magnitude.
fn int_to_sign_bytes(value: &IntInner) -> (bool, Vec<u8>) {
    #[cfg(not(feature = "gmp"))]
    {
        let (sign, bytes) = value.to_bytes_be();
        (sign == num_bigint::Sign::Minus, bytes)
    }
    #[cfg(feature = "gmp")]
    {
        let negative = *value < 0;
        let magnitude = if negative {
            (-value.clone()).to_digits::<u8>(rug::integer::Order::Msf)
        } else {
            value.to_digits::<u8>(rug::integer::Order::Msf)
        };
        (negative, magnitude)
    }
}

fn int_from_sign_bytes(negative: bool, bytes: &[u8]) -> IntInner {
    #[cfg(not(feature = "gmp"))]
    {
        let sign = if negative {
            num_bigint::Sign::Minus
        } else {
            num_bigint::Sign::Plus
        };
        num_bigint::BigInt::from_bytes_be(sign, bytes)
    }
    #[cfg(feature = "gmp")]
    {
        let magnitude = rug::Integer::from_digits(bytes, rug::integer::Order::Msf);
        if negative { -magnitude } else { magnitude }
    }
}

/// Sign and magnitude bytes of a Python `int`.
fn py_int_to_sign_bytes(value: &Bound<'_, PyAny>) -> PyResult<(bool, Vec<u8>)> {
    let negative: bool = value.call_method1("__lt__", (0,))?.extract()?;
    let magnitude = value.call_method0("__abs__")?;
    let bit_length: usize = magnitude.call_method0("bit_length")?.extract()?;
    let byte_length = bit_length.div_ceil(8);
    let bytes: Vec<u8> = magnitude
        .call_method1("to_bytes", (byte_length, "big"))?
        .extract()?;
    Ok((negative, bytes))
}

fn py_int_from_sign_bytes<'py>(
    py: Python<'py>,
    negative: bool,
    bytes: &[u8],
) -> PyResult<Bound<'py, PyAny>> {
    let magnitude = py
        .get_type::<PyInt>()
        .call_method1("from_bytes", (PyBytes::new(py, bytes), "big"))?;
    if negative {
        magnitude.call_method0("__neg__")
    } else {
        Ok(magnitude)
    }
}

/// Bit length of a big-endian magnitude byte form; zero (empty or
/// all-zero bytes) has bit length zero.
fn magnitude_bit_length(bytes: &[u8]) -> u64 {
    let Some(first) = bytes.iter().position(|&b| b != 0) else {
        return 0;
    };
    let rest = (bytes.len() - first - 1) as u64;
    rest * 8 + u64::from(8 - bytes[first].leading_zeros())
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

    /// Bit length of the value; zero has bit length zero.
    pub fn bits(&self) -> u64 {
        magnitude_bit_length(&nat_to_bytes(&self.0))
    }

    /// `self ^ exp`, matching the `Nat.pow` definition (`0 ^ 0`
    /// is `1`). `None` when the result would exceed
    /// `result_bit_cap` bits: the caller declines acceleration
    /// and falls back to the definition instead of materializing
    /// an unbounded result. Every intermediate of the squaring
    /// loop is at most the final result, so checking each
    /// product bounds the work as well as the result.
    pub fn pow(&self, exp: &Self, result_bit_cap: u64) -> Option<Self> {
        if exp.is_zero() {
            return Some(Self::from(1u64));
        }
        if self.is_zero() {
            return Some(Self::zero());
        }
        let mut result = Self::from(1u64);
        let mut base = self.clone();
        let mut remaining = exp.clone();
        let two = Self::from(2u64);
        while !remaining.is_zero() {
            if !remaining.rem(&two).is_zero() {
                result = result.mul(&base);
                if result.bits() > result_bit_cap {
                    return None;
                }
            }
            remaining = remaining.div(&two);
            if !remaining.is_zero() {
                base = base.mul(&base);
                if base.bits() > result_bit_cap {
                    return None;
                }
            }
        }
        Some(result)
    }

    pub fn land(&self, other: &Self) -> Self {
        Self(self.0.clone() & other.0.clone())
    }

    pub fn lor(&self, other: &Self) -> Self {
        Self(self.0.clone() | other.0.clone())
    }

    pub fn xor(&self, other: &Self) -> Self {
        Self(self.0.clone() ^ other.0.clone())
    }

    /// `self * 2 ^ amount`, matching the `Nat.shiftLeft`
    /// definition. `None` when the result would exceed
    /// `result_bit_cap` bits, as in `pow`.
    pub fn shift_left(&self, amount: &Self, result_bit_cap: u64) -> Option<Self> {
        if self.is_zero() {
            return Some(Self::zero());
        }
        let amount_bits = amount.to_u64()?;
        if self.bits().checked_add(amount_bits)? > result_bit_cap {
            return None;
        }
        // The power of two has `amount_bits + 1` bits, within the
        // cap because `self` has at least one bit.
        let factor = Self::from(2u64).pow(amount, result_bit_cap)?;
        Some(self.mul(&factor))
    }

    /// `self / 2 ^ amount` (floor division), matching the
    /// `Nat.shiftRight` definition.
    pub fn shift_right(&self, amount: &Self) -> Self {
        if amount >= &Self::from(self.bits()) {
            return Self::zero();
        }
        // The amount is below the bit length of `self`, so the
        // power of two is no larger than `self` itself.
        let factor = Self::from(2u64)
            .pow(amount, u64::MAX)
            .expect("power of two within the operand size");
        self.div(&factor)
    }

    /// The value as `u64` when it fits, for fields whose range is
    /// fixed by their own specification.
    pub fn to_u64(&self) -> Option<u64> {
        let bytes = nat_to_bytes(&self.0);
        if bytes.len() > 8 {
            return None;
        }
        Some(bytes.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b)))
    }

    /// Read a Python `int`. The caller has checked the type; a
    /// negative value is an error.
    pub fn from_py(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let (negative, bytes) = py_int_to_sign_bytes(value)?;
        if negative {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Natural number literal must be a non-negative integer.",
            ));
        }
        Ok(Self(nat_from_bytes(&bytes)))
    }

    pub fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py_int_from_sign_bytes(py, false, &nat_to_bytes(&self.0))
    }
}

impl From<u64> for NatValue {
    fn from(value: u64) -> Self {
        Self(NatInner::from(value))
    }
}

impl From<usize> for NatValue {
    fn from(value: usize) -> Self {
        Self(NatInner::from(value as u64))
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

    /// Bit length of the magnitude; zero has bit length zero.
    fn magnitude_bits(&self) -> u64 {
        magnitude_bit_length(&int_to_sign_bytes(&self.0).1)
    }

    /// `self ^ exp` for a `Nat` exponent, matching the `Int.pow`
    /// definition (`0 ^ 0` is `1`). `None` when the result
    /// magnitude would exceed `result_bit_cap` bits, as in
    /// `NatValue::pow`.
    pub fn pow(&self, exp: &NatValue, result_bit_cap: u64) -> Option<Self> {
        if exp.is_zero() {
            return Some(Self::from(1i64));
        }
        if self.is_zero() {
            return Some(Self::zero());
        }
        if self.magnitude_bits() == 1 {
            // `1 ^ exp` is `1`; `(-1) ^ exp` is `1` or `-1` by
            // the parity of the exponent.
            let odd = !exp.rem(&NatValue::from(2u64)).is_zero();
            return Some(Self::from(if self.is_negative() && odd {
                -1i64
            } else {
                1i64
            }));
        }
        let mut result = Self::from(1i64);
        let mut base = self.clone();
        let mut remaining = exp.clone();
        let two = NatValue::from(2u64);
        while !remaining.is_zero() {
            if !remaining.rem(&two).is_zero() {
                result = result.mul(&base);
                if result.magnitude_bits() > result_bit_cap {
                    return None;
                }
            }
            remaining = remaining.div(&two);
            if !remaining.is_zero() {
                base = base.mul(&base);
                if base.magnitude_bits() > result_bit_cap {
                    return None;
                }
            }
        }
        Some(result)
    }

    /// Bitwise operations follow the infinite two's-complement
    /// convention, matching the `Int.land` / `Int.lor` /
    /// `Int.xor` definitions and Python.
    pub fn land(&self, other: &Self) -> Self {
        Self(self.0.clone() & other.0.clone())
    }

    pub fn lor(&self, other: &Self) -> Self {
        Self(self.0.clone() | other.0.clone())
    }

    pub fn xor(&self, other: &Self) -> Self {
        Self(self.0.clone() ^ other.0.clone())
    }

    /// `self * 2 ^ amount` for a `Nat` amount, matching the
    /// `Int.shiftLeft` definition. `None` when the result
    /// magnitude would exceed `result_bit_cap` bits, as in
    /// `NatValue::pow`.
    pub fn shift_left(&self, amount: &NatValue, result_bit_cap: u64) -> Option<Self> {
        if self.is_zero() {
            return Some(Self::zero());
        }
        let amount_bits = amount.to_u64()?;
        if self.magnitude_bits().checked_add(amount_bits)? > result_bit_cap {
            return None;
        }
        let factor = NatValue::from(2u64).pow(amount, result_bit_cap)?;
        Some(self.mul(&Self::from_nat(&factor)))
    }

    /// Floor division by `2 ^ amount` for a `Nat` amount (the
    /// arithmetic right shift), matching the `Int.shiftRight`
    /// definition and Python for non-negative amounts.
    pub fn shift_right(&self, amount: &NatValue) -> Self {
        if amount >= &NatValue::from(self.magnitude_bits()) {
            return if self.is_negative() {
                Self::from(-1i64)
            } else {
                Self::zero()
            };
        }
        let factor = NatValue::from(2u64)
            .pow(amount, u64::MAX)
            .expect("power of two within the operand size");
        self.div_floor(&Self::from_nat(&factor))
    }

    /// The magnitude stored by the constructor form: the value
    /// itself for `Int.ofNat`, and `-(value + 1)` for
    /// `Int.negSucc`.
    pub fn constructor_magnitude(&self) -> NatValue {
        if self.is_negative() {
            let magnitude = -(self.0.clone() + IntInner::from(1i32));
            let (_, bytes) = int_to_sign_bytes(&magnitude);
            NatValue(nat_from_bytes(&bytes))
        } else {
            let (_, bytes) = int_to_sign_bytes(&self.0);
            NatValue(nat_from_bytes(&bytes))
        }
    }

    /// `Int.ofNat n` as a literal value.
    pub fn from_nat(value: &NatValue) -> Self {
        Self(int_from_sign_bytes(false, &nat_to_bytes(&value.0)))
    }

    /// `Int.negSucc n`, meaning `-(n + 1)`, as a literal value.
    pub fn neg_succ_from_nat(value: &NatValue) -> Self {
        Self(-(int_from_sign_bytes(false, &nat_to_bytes(&value.0)) + IntInner::from(1i32)))
    }

    /// Read a Python `int`. The caller has checked the type.
    pub fn from_py(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let (negative, bytes) = py_int_to_sign_bytes(value)?;
        Ok(Self(int_from_sign_bytes(negative, &bytes)))
    }

    pub fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (negative, bytes) = int_to_sign_bytes(&self.0);
        py_int_from_sign_bytes(py, negative, &bytes)
    }
}

impl From<i64> for IntValue {
    fn from(value: i64) -> Self {
        Self(IntInner::from(value))
    }
}

impl Display for IntValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
