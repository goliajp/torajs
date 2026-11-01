//! Seconds since the Unix epoch, and the two ASN.1 time encodings RFC 5280
//! allows in certificates.

use crate::Error;

/// A moment in time, as whole seconds since 1970-01-01T00:00:00Z, leap
/// seconds not counted.
///
/// The crate never reads a clock: callers that check validity periods pass
/// the current time in as a `UnixTime`.
///
/// ```
/// use torajs_x509::UnixTime;
///
/// let t = UnixTime::from_generalized_time(b"20500101000000Z")?;
/// assert_eq!(t, UnixTime::from_secs(2_524_608_000));
/// assert_eq!(t.as_secs(), 2_524_608_000);
/// # Ok::<(), torajs_x509::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnixTime(u64);

impl UnixTime {
    /// The moment `secs` seconds after the Unix epoch.
    #[must_use]
    pub const fn from_secs(secs: u64) -> Self {
        UnixTime(secs)
    }

    /// The number of seconds since the Unix epoch.
    #[must_use]
    pub const fn as_secs(self) -> u64 {
        self.0
    }

    /// Parses the contents of a UTCTime value in the form RFC 5280
    /// §4.1.2.5.1 requires: `YYMMDDHHMMSSZ`, seconds present, UTC only.
    ///
    /// `YY` of 50 or more is 19YY, below 50 is 20YY.
    ///
    /// # Errors
    ///
    /// [`Error::BadDerTime`] when the value is not exactly in that form,
    /// names an impossible date or time, or a moment before the Unix epoch
    /// (any `YY` from 50 to 69).
    pub fn from_utc_time(value: &[u8]) -> Result<Self, Error> {
        let [y0, y1, rest @ .., b'Z'] = value else {
            return Err(Error::BadDerTime);
        };
        let yy = u64::from(digit(*y0)? * 10 + digit(*y1)?);
        let year = if yy >= 50 { 1900 + yy } else { 2000 + yy };
        from_fields(year, rest)
    }

    /// Parses the contents of a GeneralizedTime value in the form RFC 5280
    /// §4.1.2.5.2 requires: `YYYYMMDDHHMMSSZ`, seconds present, no
    /// fractional seconds, UTC only.
    ///
    /// # Errors
    ///
    /// [`Error::BadDerTime`] when the value is not exactly in that form,
    /// names an impossible date or time, or a moment before the Unix epoch.
    pub fn from_generalized_time(value: &[u8]) -> Result<Self, Error> {
        let [y0, y1, y2, y3, rest @ .., b'Z'] = value else {
            return Err(Error::BadDerTime);
        };
        let hi = u64::from(digit(*y0)? * 10 + digit(*y1)?);
        let lo = u64::from(digit(*y2)? * 10 + digit(*y3)?);
        from_fields(hi * 100 + lo, rest)
    }
}

const UNIX_EPOCH_YEAR: u64 = 1970;
const SECS_PER_DAY: u64 = 24 * 60 * 60;

// `fields` is `MMDDHHMMSS`, between the year digits and the closing `Z`
fn from_fields(year: u64, fields: &[u8]) -> Result<UnixTime, Error> {
    let [m0, m1, d0, d1, h0, h1, i0, i1, s0, s1] = *fields else {
        return Err(Error::BadDerTime);
    };
    let month = two_digits(m0, m1, 1, 12)?;
    let day = two_digits(d0, d1, 1, days_in_month(year, month))?;
    let hour = two_digits(h0, h1, 0, 23)?;
    let minute = two_digits(i0, i1, 0, 59)?;
    // a leap second (60) is rejected: the epoch count leaves leap seconds
    // out, so 23:59:60 has no value of its own, and RFC 5280 profiles
    // certificates whose issuers never need one
    let second = two_digits(s0, s1, 0, 59)?;

    // a certificate dated before the epoch has no representation as a
    // UnixTime; it is rejected rather than clamped to 0, which would let a
    // malformed or forged date pass as a real one
    if year < UNIX_EPOCH_YEAR {
        return Err(Error::BadDerTime);
    }
    let days = days_before_year(year) - days_before_year(UNIX_EPOCH_YEAR)
        + days_before_month(year, month)
        + u64::from(day - 1);
    let secs =
        days * SECS_PER_DAY + u64::from(hour) * 3600 + u64::from(minute) * 60 + u64::from(second);
    Ok(UnixTime(secs))
}

fn digit(b: u8) -> Result<u8, Error> {
    if b.is_ascii_digit() {
        Ok(b - b'0')
    } else {
        Err(Error::BadDerTime)
    }
}

fn two_digits(hi: u8, lo: u8, min: u8, max: u8) -> Result<u8, Error> {
    let v = digit(hi)? * 10 + digit(lo)?;
    if v < min || v > max {
        return Err(Error::BadDerTime);
    }
    Ok(v)
}

fn is_leap_year(year: u64) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

fn days_in_month(year: u64, month: u8) -> u8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

// days from 0001-01-01 to the first day of `year`, proleptic Gregorian
fn days_before_year(year: u64) -> u64 {
    let y = year - 1;
    y * 365 + y / 4 - y / 100 + y / 400
}

fn days_before_month(year: u64, month: u8) -> u64 {
    (1..month).map(|m| u64::from(days_in_month(year, m))).sum()
}
