//! One stream over plain bytes: the check of the state's memory, its
//! setup, and one chunk through the encoder or decoder.

use core::ffi::CStr;

use torajs_flate::cpu::CpuFeatures;
use torajs_flate::deflate::{Deflate, DeflateError, Level};
use torajs_flate::inflate::{Inflate, InflateError};
use torajs_flate::{Flush, Format, Progress, Status};

/// The least output room a chunk's first encoder or decoder call gets.
const MIN_ROOM: usize = 1024;

/// Which way a stream runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Compress,
    Decompress,
}

impl Direction {
    /// The bytes of state a stream of this direction keeps.
    pub const fn state_size(self) -> usize {
        match self {
            Direction::Compress => Deflate::SIZE,
            Direction::Decompress => Inflate::SIZE,
        }
    }
}

/// Why a kernel refused; every one is a TypeError to the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The state memory is not a whole buffer from its start, of
    /// exactly the state's size and 8-byte aligned; or a direction or
    /// format number names none.
    State,
    /// A chunk that is no BufferSource.
    Chunk,
    /// Compressed input that is malformed, truncated, or followed by
    /// more bytes after the end of the stream.
    Data,
    /// Input after the stream was finished.
    Finished,
}

impl Error {
    /// The message of the TypeError.
    pub fn message(self) -> &'static CStr {
        match self {
            Error::State => c"The stream's state is not a state of this stream",
            Error::Chunk => c"The chunk must be an ArrayBuffer or an ArrayBufferView",
            Error::Data => c"The compressed data is invalid or incomplete",
            Error::Finished => c"The stream is already finished",
        }
    }
}

/// Whether `state`, viewed from byte `byte_offset` of its buffer, can
/// hold a stream of direction `dir`: the encoder and decoder states are
/// read in place, so a view into the middle of a buffer, one of another
/// length or one off the 8-byte alignment is refused.
pub fn check_state(byte_offset: i64, state: &[u8], dir: Direction) -> Result<(), Error> {
    let aligned = state.as_ptr().cast::<u64>().is_aligned();
    if byte_offset != 0 || state.len() != dir.state_size() || !aligned {
        return Err(Error::State);
    }
    Ok(())
}

/// Starts a stream of direction `dir` in `format` in `state`;
/// compression is at level 6, as zlib's default.
///
/// # Safety
/// `state` passed [`check_state`] for `dir` and is all zeroes.
pub unsafe fn init(state: &mut [u8], dir: Direction, format: Format) {
    let cpu = CpuFeatures::compile_time();
    match dir {
        Direction::Compress => {
            unsafe { Deflate::from_zeroed(state) }.reset(format, Level::DEFAULT, cpu)
        }
        Direction::Decompress => unsafe { Inflate::from_zeroed(state) }.reset(format, cpu),
    }
}

fn flush(finish: bool) -> Flush {
    if finish { Flush::Finish } else { Flush::More }
}

/// Compresses `chunk` into the stream in `state`; with `finish`, ends
/// the stream and answers the rest of its output with the trailer.
///
/// # Safety
/// `state` passed [`check_state`] for [`Direction::Compress`] and was
/// written only by [`init`] and this function since it was zeroed.
pub unsafe fn compress(state: &mut [u8], chunk: &[u8], finish: bool) -> Result<Vec<u8>, Error> {
    let d = unsafe { Deflate::from_bytes_mut(state) }.map_err(|_| Error::State)?;
    let f = flush(finish);
    drive(chunk, |i, o| {
        d.deflate(i, o, f).map_err(|e| match e {
            DeflateError::InputAfterFinish => Error::Finished,
            _ => Error::State,
        })
    })
}

/// Decompresses `chunk` from the stream in `state`; with `finish`, a
/// stream that has not ended is an error.
///
/// # Safety
/// `state` passed [`check_state`] for [`Direction::Decompress`] and was
/// written only by [`init`] and this function since it was zeroed.
pub unsafe fn decompress(state: &mut [u8], chunk: &[u8], finish: bool) -> Result<Vec<u8>, Error> {
    let d = unsafe { Inflate::from_bytes_mut(state) }.map_err(|_| Error::State)?;
    let f = flush(finish);
    drive(chunk, |i, o| {
        d.inflate(i, o, f).map_err(|e| match e {
            InflateError::NotReset => Error::State,
            _ => Error::Data,
        })
    })
}

/// Runs `step` over `input` until it wants more input or the stream has
/// ended with all input consumed, collecting the output. Input left
/// after the end goes to `step` again, which reports it as an error.
fn drive(
    mut input: &[u8],
    mut step: impl FnMut(&[u8], &mut [u8]) -> Result<Progress, Error>,
) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    // the room is zeroed before each call, so a small chunk starts small
    let mut room = input.len().saturating_mul(2).max(MIN_ROOM);
    loop {
        let start = out.len();
        out.resize(start + room, 0);
        let p = step(input, &mut out[start..])?;
        out.truncate(start + p.produced);
        input = &input[p.consumed..];
        match p.status {
            Status::NeedOutput => room = room.saturating_mul(2),
            Status::Done if !input.is_empty() => {}
            Status::NeedInput | Status::Done => return Ok(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zeroed, 8-byte aligned memory of `len` bytes.
    fn zeroed(len: usize) -> Vec<u64> {
        vec![0u64; len.div_ceil(8)]
    }

    fn bytes(mem: &mut [u64], len: usize) -> &mut [u8] {
        unsafe { core::slice::from_raw_parts_mut(mem.as_mut_ptr().cast::<u8>(), len) }
    }

    fn sample() -> Vec<u8> {
        (0..200_000u32)
            .flat_map(|i| format!("line {} of {}\n", i % 977, i / 3).into_bytes())
            .collect()
    }

    /// Compresses `data` in chunks of `size` and decompresses the result
    /// in chunks of `back`.
    fn round_trip(format: Format, data: &[u8], size: usize, back: usize) -> Vec<u8> {
        let n = Direction::Compress.state_size();
        let mut cm = zeroed(n);
        let cs = bytes(&mut cm, n);
        check_state(0, cs, Direction::Compress).unwrap();
        unsafe { init(cs, Direction::Compress, format) };
        let mut packed = Vec::new();
        for c in data.chunks(size) {
            packed.extend(unsafe { compress(cs, c, false) }.unwrap());
        }
        packed.extend(unsafe { compress(cs, &[], true) }.unwrap());
        assert!(packed.len() < data.len() / 2);

        let n = Direction::Decompress.state_size();
        let mut dm = zeroed(n);
        let ds = bytes(&mut dm, n);
        check_state(0, ds, Direction::Decompress).unwrap();
        unsafe { init(ds, Direction::Decompress, format) };
        let mut plain = Vec::new();
        for c in packed.chunks(back) {
            plain.extend(unsafe { decompress(ds, c, false) }.unwrap());
        }
        plain.extend(unsafe { decompress(ds, &[], true) }.unwrap());
        plain
    }

    #[test]
    fn every_format_round_trips_in_any_chunking() {
        let data = sample();
        for format in [Format::Zlib, Format::Raw, Format::Gzip] {
            assert_eq!(round_trip(format, &data, 65_536, 65_536), data);
            let head = &data[..60_000];
            assert_eq!(round_trip(format, head, 1000, 1), head);
        }
    }

    #[test]
    fn heads_are_the_formats_own() {
        let n = Direction::Compress.state_size();
        for (format, head) in [
            (Format::Zlib, &[0x78, 0x9c][..]),
            (Format::Gzip, &[0x1f, 0x8b, 0x08][..]),
        ] {
            let mut m = zeroed(n);
            let s = bytes(&mut m, n);
            unsafe { init(s, Direction::Compress, format) };
            let out = unsafe { compress(s, b"abc", true) }.unwrap();
            assert_eq!(&out[..head.len()], head);
        }
    }

    #[test]
    fn a_state_of_another_shape_is_refused() {
        let n = Direction::Compress.state_size();
        let mut m = zeroed(n + 16);
        let all = bytes(&mut m, n + 16);
        assert_eq!(check_state(0, &all[..n], Direction::Compress), Ok(()));
        // a view eight bytes into its buffer, though aligned and long enough
        assert_eq!(
            check_state(8, &all[8..n + 8], Direction::Compress),
            Err(Error::State)
        );
        assert_eq!(
            check_state(0, &all[..n + 8], Direction::Compress),
            Err(Error::State)
        );
        assert_eq!(
            check_state(0, &all[..n - 8], Direction::Compress),
            Err(Error::State)
        );
        assert_eq!(
            check_state(0, &all[1..n + 1], Direction::Compress),
            Err(Error::State)
        );
        // a compression state is no decompression state, and back
        assert_eq!(
            check_state(0, &all[..n], Direction::Decompress),
            Err(Error::State)
        );
        let d = Direction::Decompress.state_size();
        assert_eq!(
            check_state(0, &all[..d], Direction::Compress),
            Err(Error::State)
        );
    }

    #[test]
    fn bad_and_cut_data_and_trailing_bytes_are_errors() {
        let n = Direction::Decompress.state_size();
        let start = |m: &mut Vec<u64>, format| {
            *m = zeroed(n);
            let s = bytes(m, n);
            unsafe { init(s, Direction::Decompress, format) };
        };
        let mut m = Vec::new();
        start(&mut m, Format::Zlib);
        assert_eq!(
            unsafe { decompress(bytes(&mut m, n), b"not zlib", false) },
            Err(Error::Data)
        );

        let data = sample();
        let packed = {
            let c = Direction::Compress.state_size();
            let mut cm = zeroed(c);
            let cs = bytes(&mut cm, c);
            unsafe { init(cs, Direction::Compress, Format::Gzip) };
            unsafe { compress(cs, &data, true) }.unwrap()
        };
        start(&mut m, Format::Gzip);
        let s = bytes(&mut m, n);
        let half = &packed[..packed.len() / 2];
        assert!(unsafe { decompress(s, half, false) }.is_ok());
        assert_eq!(unsafe { decompress(s, &[], true) }, Err(Error::Data));

        // a second gzip member after the first is not one stream
        start(&mut m, Format::Gzip);
        let twice = [packed.as_slice(), packed.as_slice()].concat();
        assert_eq!(
            unsafe { decompress(bytes(&mut m, n), &twice, false) },
            Err(Error::Data)
        );
        start(&mut m, Format::Gzip);
        let s = bytes(&mut m, n);
        assert_eq!(unsafe { decompress(s, &packed, false) }, Ok(data));
        assert_eq!(unsafe { decompress(s, &[0], false) }, Err(Error::Data));
    }

    #[test]
    fn input_after_finish_is_refused() {
        let n = Direction::Compress.state_size();
        let mut m = zeroed(n);
        let s = bytes(&mut m, n);
        unsafe { init(s, Direction::Compress, Format::Raw) };
        assert!(unsafe { compress(s, b"abc", true) }.is_ok());
        assert_eq!(unsafe { compress(s, b"d", false) }, Err(Error::Finished));
    }
}
