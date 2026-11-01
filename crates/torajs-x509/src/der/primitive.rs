//! Readers for the primitive universal types.

use super::{Reader, Tag};
use crate::{Error, UnixTime};

/// The contents of a `BIT STRING`: whole bytes plus the count of unused
/// low bits in the last byte, which DER requires to be zero.
///
/// ```
/// use torajs_x509::Error;
/// use torajs_x509::der::Reader;
///
/// // BIT STRING of 7 bits, 1000000
/// let bits = Reader::read_all(&[0x03, 0x02, 0x01, 0x80], Reader::read_bit_string)?;
/// assert_eq!((bits.unused_bits(), bits.bytes()), (1, &[0x80][..]));
/// // a set unused bit is BER, not DER
/// assert_eq!(
///     Reader::read_all(&[0x03, 0x02, 0x01, 0x81], Reader::read_bit_string),
///     Err(Error::BadDer)
/// );
/// # Ok::<(), Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BitString<'a> {
    unused_bits: u8,
    bytes: &'a [u8],
}

impl<'a> BitString<'a> {
    /// How many low bits of the last byte are not part of the string (0–7).
    #[must_use]
    pub const fn unused_bits(&self) -> u8 {
        self.unused_bits
    }

    /// The bytes holding the bits, first bit in the high bit of the first
    /// byte.
    #[must_use]
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

impl<'a> Reader<'a> {
    /// Reads a non-negative `INTEGER` and returns its big-endian magnitude
    /// without the sign octet: no leading zero byte except for the value
    /// zero itself, which is `[0]`.
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] for an empty, negative or non-minimal encoding
    /// (X.690 §8.3.2).
    pub fn read_nonnegative_integer(&mut self) -> Result<&'a [u8], Error> {
        let value = self.read(Tag::INTEGER)?;
        match value {
            [] => Err(Error::BadDer),
            [first, ..] if first & 0x80 != 0 => Err(Error::BadDer),
            [0, second, ..] if second & 0x80 == 0 => Err(Error::BadDer),
            [0, magnitude @ ..] if !magnitude.is_empty() => Ok(magnitude),
            _ => Ok(value),
        }
    }

    /// Reads a non-negative `INTEGER` that fits in a `u64`.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read_nonnegative_integer`], and [`Error::BadDer`] when the
    /// value is 2^64 or more.
    pub fn read_u64(&mut self) -> Result<u64, Error> {
        let magnitude = self.read_nonnegative_integer()?;
        if magnitude.len() > 8 {
            return Err(Error::BadDer);
        }
        Ok(magnitude
            .iter()
            .fold(0, |acc, &b| (acc << 8) | u64::from(b)))
    }

    /// Reads a `BOOLEAN`; DER allows only `0x00` and `0xff` (X.690 §11.1).
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] for any other contents.
    pub fn read_bool(&mut self) -> Result<bool, Error> {
        match self.read(Tag::BOOLEAN)? {
            [0x00] => Ok(false),
            [0xff] => Ok(true),
            _ => Err(Error::BadDer),
        }
    }

    /// Reads a `NULL`.
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] when the contents are not empty.
    pub fn read_null(&mut self) -> Result<(), Error> {
        if self.read(Tag::NULL)?.is_empty() {
            Ok(())
        } else {
            Err(Error::BadDer)
        }
    }

    /// Reads an `OCTET STRING`.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read`].
    pub fn read_octet_string(&mut self) -> Result<&'a [u8], Error> {
        self.read(Tag::OCTET_STRING)
    }

    /// Reads an `OBJECT IDENTIFIER` and returns its encoded contents, to be
    /// compared byte for byte with known identifiers.
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] when the contents are empty, a subidentifier
    /// starts with the padding octet `0x80`, or the last subidentifier is
    /// unterminated (X.690 §8.19.2).
    pub fn read_oid(&mut self) -> Result<&'a [u8], Error> {
        let value = self.read(Tag::OID)?;
        let last = value.last().ok_or(Error::BadDer)?;
        let padded = value
            .iter()
            .enumerate()
            .any(|(i, &b)| b == 0x80 && (i == 0 || value[i - 1] & 0x80 == 0));
        if last & 0x80 != 0 || padded {
            return Err(Error::BadDer);
        }
        Ok(value)
    }

    /// Reads a `BIT STRING` (X.690 §8.6, §11.2).
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] when the unused-bit count is missing or above 7,
    /// non-zero on an empty string, or the unused bits are not all zero.
    pub fn read_bit_string(&mut self) -> Result<BitString<'a>, Error> {
        let (&unused_bits, bytes) = self
            .read(Tag::BIT_STRING)?
            .split_first()
            .ok_or(Error::BadDer)?;
        let ok = match bytes.last() {
            None => unused_bits == 0,
            Some(&last) => unused_bits <= 7 && last & ((1u8 << unused_bits) - 1) == 0,
        };
        if !ok {
            return Err(Error::BadDer);
        }
        Ok(BitString { unused_bits, bytes })
    }

    /// Reads a `BIT STRING` that carries whole bytes (a key or a
    /// signature), requiring an unused-bit count of zero.
    ///
    /// # Errors
    ///
    /// As for [`Reader::read_bit_string`], and [`Error::BadDer`] when the
    /// unused-bit count is not zero.
    pub fn read_bit_string_bytes(&mut self) -> Result<&'a [u8], Error> {
        let bits = self.read_bit_string()?;
        if bits.unused_bits != 0 {
            return Err(Error::BadDer);
        }
        Ok(bits.bytes)
    }

    /// Reads a `UTCTime` or a `GeneralizedTime`, whichever comes next.
    ///
    /// # Errors
    ///
    /// [`Error::BadDer`] for another tag or a malformed TLV,
    /// [`Error::BadDerTime`] for malformed contents (see
    /// [`UnixTime::from_utc_time`] and [`UnixTime::from_generalized_time`]).
    pub fn read_time(&mut self) -> Result<UnixTime, Error> {
        if self.peek(Tag::UTC_TIME) {
            UnixTime::from_utc_time(self.read(Tag::UTC_TIME)?)
        } else {
            UnixTime::from_generalized_time(self.read(Tag::GENERALIZED_TIME)?)
        }
    }
}
