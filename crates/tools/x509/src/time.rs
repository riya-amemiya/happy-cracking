use crate::Error;
use crate::der::{self, GENERALIZED_TIME, Reader, UTC_TIME};

const UNIX_EPOCH_YEAR: u64 = 1970;
const DAYS_BEFORE_UNIX_EPOCH: u64 = 1969 * 365 + 477;

pub(crate) fn check_validity(validity: &[u8], now: u64) -> Result<(), Error> {
    der::read_all(validity, Error::BadDer, |reader| {
        let not_before = read_time(reader)?;
        let not_after = read_time(reader)?;
        if not_before > not_after {
            return Err(Error::InvalidCertValidity);
        }
        if now < not_before {
            return Err(Error::CertNotValidYet);
        }
        if now > not_after {
            return Err(Error::CertExpired);
        }
        Ok(())
    })
}

fn read_time(reader: &mut Reader<'_>) -> Result<u64, Error> {
    let utc = reader.peek(UTC_TIME);
    let tag = if utc { UTC_TIME } else { GENERALIZED_TIME };
    reader.nested(tag, Error::TrailingData, |value| {
        let year = if utc {
            let low = two_digits(value, 0, 99)?;
            let high = if low >= 50 { 19 } else { 20 };
            high * 100 + low
        } else {
            let high = two_digits(value, 0, 99)?;
            let low = two_digits(value, 0, 99)?;
            high * 100 + low
        };
        let month = two_digits(value, 1, 12)?;
        let day = two_digits(value, 1, days_in_month(year, month))?;
        let hours = two_digits(value, 0, 23)?;
        let minutes = two_digits(value, 0, 59)?;
        let seconds = two_digits(value, 0, 59)?;
        if value.byte() != Some(b'Z') {
            return Err(Error::BadDerTime);
        }
        seconds_since_epoch(year, month, day, hours * 3600 + minutes * 60 + seconds)
    })
}

fn two_digits(reader: &mut Reader<'_>, min: u64, max: u64) -> Result<u64, Error> {
    let high = digit(reader)?;
    let low = digit(reader)?;
    let value = high * 10 + low;
    if value < min || value > max {
        return Err(Error::BadDerTime);
    }
    Ok(value)
}

fn digit(reader: &mut Reader<'_>) -> Result<u64, Error> {
    match reader.byte() {
        Some(byte @ b'0'..=b'9') => Ok(u64::from(byte - b'0')),
        _ => Err(Error::BadDerTime),
    }
}

fn seconds_since_epoch(year: u64, month: u64, day: u64, seconds: u64) -> Result<u64, Error> {
    if year < UNIX_EPOCH_YEAR {
        return Err(Error::BadDerTime);
    }
    let previous = year - 1;
    let days_before_year =
        previous * 365 + previous / 4 - previous / 100 + previous / 400 - DAYS_BEFORE_UNIX_EPOCH;
    let days_before_month: u64 = (1..month).map(|m| days_in_month(year, m)).sum();
    let days = days_before_year + days_before_month + day - 1;
    Ok(days * 86_400 + seconds)
}

const fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
