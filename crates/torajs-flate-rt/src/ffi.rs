//! The kernels the injected classes call: the value conversions around
//! [`crate::stream`], and the TypeError each refusal leaves pending.

use core::ffi::c_char;

use torajs_anyvalue::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr};
use torajs_buffer::arraybuffer::buffer_source;
use torajs_buffer::typedarray::{Kind, is_typedarray, kind_of, resolve_for_write};
use torajs_buffer::typedarray_props::__torajs_typedarray_byte_offset;
use torajs_buffer::uint8array_convert::mint_uint8;
use torajs_flate::Format;

use crate::stream::{Direction, Error, check_state, compress, decompress, init};

unsafe extern "C" {
    fn __torajs_throw_type_error(msg: *const c_char);
}

fn raise(e: Error) {
    unsafe { __torajs_throw_type_error(e.message().as_ptr()) };
}

/// The direction numbers of [`__torajs_flate_init`].
fn direction(n: f64) -> Result<Direction, Error> {
    match n as u8 {
        0 => Ok(Direction::Compress),
        1 => Ok(Direction::Decompress),
        _ => Err(Error::State),
    }
}

/// The format numbers of [`__torajs_flate_init`], in the order of the
/// CompressionFormat enumeration's supported values.
fn format(n: f64) -> Result<Format, Error> {
    match n as u8 {
        0 => Ok(Format::Zlib),
        1 => Ok(Format::Raw),
        2 => Ok(Format::Gzip),
        _ => Err(Error::State),
    }
}

/// The bytes of a chunk, which must be a BufferSource.
///
/// # Safety
/// `v` is a live AnyValue; the slice lives until user code runs.
unsafe fn chunk_bytes<'a>(v: AnyValue) -> Result<&'a [u8], Error> {
    unsafe { buffer_source(v) }.ok_or(Error::Chunk)
}

/// The bytes of a stream's state array, checked for direction `dir`.
///
/// # Safety
/// `st` is a live AnyValue; the slice lives until user code runs.
unsafe fn state_bytes<'a>(st: AnyValue, dir: Direction) -> Result<&'a mut [u8], Error> {
    if !is_typedarray(st) {
        return Err(Error::State);
    }
    let p = as_void_ptr(st);
    if unsafe { kind_of(p) } != Kind::Uint8 {
        return Err(Error::State);
    }
    let offset = unsafe { __torajs_typedarray_byte_offset(st) };
    let (base, len) = unsafe { resolve_for_write(p) }.ok_or(Error::State)?;
    let bytes = unsafe { core::slice::from_raw_parts_mut(base, len as usize) };
    check_state(offset, bytes, dir)?;
    Ok(bytes)
}

/// Starts a stream in `st`, a fresh zero-filled `Uint8Array` of the
/// state's size: `dir` 0 compresses, 1 decompresses; `fmt` 0 is
/// `"deflate"`, 1 `"deflate-raw"`, 2 `"gzip"`. Answers 1, or 0 with a
/// pending TypeError for an `st` that is not a whole buffer of exactly
/// that size, or numbers outside these.
///
/// # Safety
/// `st` is a live AnyValue (borrowed) that no stream has started in.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_flate_init(st: AnyValue, dir: f64, fmt: f64) -> i64 {
    let started: Result<(), Error> = (|| {
        let (dir, fmt) = (direction(dir)?, format(fmt)?);
        let state = unsafe { state_bytes(st, dir) }?;
        unsafe { init(state, dir, fmt) };
        Ok(())
    })();
    match started {
        Ok(()) => 1,
        Err(e) => {
            raise(e);
            0
        }
    }
}

/// One chunk through the stream in `st` in direction `dir`; a nonzero
/// `finish` ends the stream.
///
/// # Safety
/// `st` and `chunk` are live AnyValues (borrowed).
unsafe fn push(st: AnyValue, chunk: AnyValue, finish: f64, dir: Direction) -> AnyValue {
    let out: Result<Vec<u8>, Error> = (|| {
        let input = unsafe { chunk_bytes(chunk) }?;
        let state = unsafe { state_bytes(st, dir) }?;
        let finish = finish != 0.0;
        match dir {
            Direction::Compress => unsafe { compress(state, input, finish) },
            Direction::Decompress => unsafe { decompress(state, input, finish) },
        }
    })();
    match out {
        Ok(bytes) => unsafe { mint_uint8(&bytes) },
        Err(e) => {
            raise(e);
            VALUE_UNDEFINED
        }
    }
}

/// Compresses `chunk` into the stream `__torajs_flate_init` started in
/// `st` with direction 0, answering the output as a new `Uint8Array`
/// (of length 0 when there is none yet); a nonzero `finish` ends the
/// stream. The input is copied into the encoder before any user code
/// can run. A `chunk` that is no BufferSource, or input after the end,
/// answers `undefined` with a pending TypeError.
///
/// # Safety
/// `st` and `chunk` are live AnyValues (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_flate_deflate(
    st: AnyValue,
    chunk: AnyValue,
    finish: f64,
) -> AnyValue {
    unsafe { push(st, chunk, finish, Direction::Compress) }
}

/// Decompresses `chunk` from the stream `__torajs_flate_init` started
/// in `st` with direction 1, as `__torajs_flate_deflate` compresses;
/// malformed data, bytes after the end of the stream, or with `finish`
/// a stream that has not ended, answer `undefined` with a pending
/// TypeError.
///
/// # Safety
/// `st` and `chunk` are live AnyValues (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_flate_inflate(
    st: AnyValue,
    chunk: AnyValue,
    finish: f64,
) -> AnyValue {
    unsafe { push(st, chunk, finish, Direction::Decompress) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_anyvalue::nanbox::{
        VALUE_NULL, VALUE_TRUE, box_double, box_int32, try_box_short_str,
    };

    #[test]
    fn a_value_that_is_no_buffer_source_is_no_chunk() {
        let s = try_box_short_str(b"abc").unwrap();
        for v in [
            VALUE_UNDEFINED,
            VALUE_NULL,
            VALUE_TRUE,
            box_int32(7),
            box_double(1.5),
            s,
        ] {
            assert_eq!(unsafe { chunk_bytes(v) }, Err(Error::Chunk));
            assert_eq!(
                unsafe { state_bytes(v, Direction::Compress) },
                Err(Error::State)
            );
        }
    }

    #[test]
    fn direction_and_format_numbers() {
        assert_eq!(direction(0.0), Ok(Direction::Compress));
        assert_eq!(direction(1.0), Ok(Direction::Decompress));
        assert_eq!(direction(2.0), Err(Error::State));
        assert_eq!(format(0.0), Ok(Format::Zlib));
        assert_eq!(format(1.0), Ok(Format::Raw));
        assert_eq!(format(2.0), Ok(Format::Gzip));
        assert_eq!(format(3.0), Err(Error::State));
    }
}
