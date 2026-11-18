//! The zlib (RFC 1950) and gzip (RFC 1952) framing around the DEFLATE
//! data: header checks, the running checksum of the output, and the
//! trailer.

#![forbid(unsafe_code)]

use super::bits::Bits;
use super::state::{BLOCK, DONE};
use super::{Inflate, InflateError};
use crate::cpu::CpuFeatures;
use crate::{Format, adler32, crc32};

pub(super) const RAW: u8 = 0;
pub(super) const ZLIB: u8 = 1;
pub(super) const GZIP: u8 = 2;

pub(super) const ZLIB_HEADER: u8 = 12;
pub(super) const GZIP_HEADER: u8 = 13;
const GZIP_XLEN: u8 = 14;
const GZIP_EXTRA: u8 = 15;
const GZIP_NAME: u8 = 16;
const GZIP_COMMENT: u8 = 17;
const GZIP_HCRC: u8 = 18;
pub(super) const TRAILER: u8 = 19;
const TRAILER_SIZE: u8 = 20;

const FHCRC: u32 = 2;
const FEXTRA: u32 = 4;
const FNAME: u32 = 8;
const FCOMMENT: u32 = 16;
const FRESERVED: u32 = 0xe0;

pub(super) fn format_code(format: Format) -> u8 {
    match format {
        Format::Raw => RAW,
        Format::Zlib => ZLIB,
        Format::Gzip => GZIP,
    }
}

pub(super) fn first_stage(format: Format) -> u8 {
    match format {
        Format::Raw => BLOCK,
        Format::Zlib => ZLIB_HEADER,
        Format::Gzip => GZIP_HEADER,
    }
}

/// The value the running checksum starts from.
pub(super) fn initial_check(format: Format) -> u32 {
    match format {
        Format::Zlib => 1,
        Format::Raw | Format::Gzip => 0,
    }
}

pub(super) fn is_header(stage: u8) -> bool {
    (ZLIB_HEADER..=GZIP_HCRC).contains(&stage)
}

pub(super) fn is_trailer(stage: u8) -> bool {
    (TRAILER..=TRAILER_SIZE).contains(&stage)
}

/// Folds output into the checksum and the length the trailer checks.
pub(super) fn sum(st: &mut Inflate, out: &[u8]) {
    match st.format {
        ZLIB => st.check = adler32::update(st.check, out),
        GZIP => {
            st.check = crc32::update(CpuFeatures::from_bits(st.cpu), st.check, out);
            st.total = st.total.wrapping_add(out.len() as u32);
        }
        _ => {}
    }
}

fn byte(b: &mut Bits<'_>) -> Option<u8> {
    if !b.need(8) {
        return None;
    }
    let v = b.peek(8) as u8;
    b.consume(8);
    Some(v)
}

/// Reads a gzip header byte, folding it into the header CRC kept in
/// `check` while the header is read.
fn header_byte(st: &mut Inflate, b: &mut Bits<'_>) -> Option<u8> {
    let v = byte(b)?;
    st.check = crc32::update(CpuFeatures::from_bits(st.cpu), st.check, &[v]);
    Some(v)
}

/// Runs the header stages. Returns `false` when the input runs out
/// first; on success the stage is the first block header.
pub(super) fn header(st: &mut Inflate, b: &mut Bits<'_>) -> Result<bool, InflateError> {
    loop {
        match st.stage {
            ZLIB_HEADER => {
                if !b.need(16) {
                    return Ok(false);
                }
                let cmf = b.peek(8);
                let flg = b.peek(16) >> 8;
                if cmf & 15 != 8 || cmf >> 4 > 7 || !(cmf << 8 | flg).is_multiple_of(31) {
                    return Err(InflateError::InvalidHeader);
                }
                if flg & 0x20 != 0 {
                    return Err(InflateError::PresetDictionary);
                }
                b.consume(16);
                st.check = 1;
                st.stage = BLOCK;
                return Ok(true);
            }
            GZIP_HEADER => {
                while st.counter < 10 {
                    let Some(v) = header_byte(st, b) else {
                        return Ok(false);
                    };
                    let v = u32::from(v);
                    let ok = match st.counter {
                        0 => v == 0x1f,
                        1 => v == 0x8b,
                        2 => v == 8,
                        3 => v & FRESERVED == 0,
                        _ => true,
                    };
                    if !ok {
                        return Err(InflateError::InvalidHeader);
                    }
                    if st.counter == 3 {
                        st.length = v;
                    }
                    st.counter += 1;
                }
                st.counter = 0;
                st.stage = GZIP_XLEN;
            }
            GZIP_XLEN => {
                if st.length & FEXTRA != 0 {
                    while st.counter < 2 {
                        let Some(v) = header_byte(st, b) else {
                            return Ok(false);
                        };
                        st.distance |= u32::from(v) << (8 * st.counter);
                        st.counter += 1;
                    }
                }
                st.stage = GZIP_EXTRA;
            }
            GZIP_EXTRA => {
                while st.length & FEXTRA != 0 && st.distance > 0 {
                    if header_byte(st, b).is_none() {
                        return Ok(false);
                    }
                    st.distance -= 1;
                }
                st.stage = GZIP_NAME;
            }
            GZIP_NAME | GZIP_COMMENT => {
                let flag = if st.stage == GZIP_NAME {
                    FNAME
                } else {
                    FCOMMENT
                };
                if st.length & flag != 0 {
                    loop {
                        match header_byte(st, b) {
                            None => return Ok(false),
                            Some(0) => break,
                            Some(_) => {}
                        }
                    }
                }
                st.counter = 0;
                st.stage += 1;
            }
            GZIP_HCRC => {
                if st.length & FHCRC != 0 {
                    if !b.need(16) {
                        return Ok(false);
                    }
                    if b.peek(16) != st.check & 0xffff {
                        return Err(InflateError::HeaderChecksumMismatch);
                    }
                    b.consume(16);
                }
                st.check = 0;
                st.length = 0;
                st.distance = 0;
                st.counter = 0;
                st.stage = BLOCK;
                return Ok(true);
            }
            _ => return Err(InflateError::NotReset),
        }
    }
}

/// Runs the trailer stages, after the last block and with the bit
/// reader on a byte boundary. Returns `false` when the input runs out
/// first; on success the stage is `DONE`.
pub(super) fn trailer(st: &mut Inflate, b: &mut Bits<'_>) -> Result<bool, InflateError> {
    if st.stage == TRAILER {
        if !b.need(32) {
            return Ok(false);
        }
        let v = b.peek(32);
        let stored = if st.format == ZLIB { v.swap_bytes() } else { v };
        if stored != st.check {
            return Err(InflateError::ChecksumMismatch);
        }
        b.consume(32);
        st.stage = if st.format == GZIP {
            TRAILER_SIZE
        } else {
            DONE
        };
    }
    if st.stage == TRAILER_SIZE {
        if !b.need(32) {
            return Ok(false);
        }
        if b.peek(32) != st.total {
            return Err(InflateError::LengthMismatch);
        }
        b.consume(32);
        st.stage = DONE;
    }
    Ok(true)
}
