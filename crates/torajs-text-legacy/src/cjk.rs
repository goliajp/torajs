//! The decode kernels of the multi-byte CJK encodings, one per
//! encoding, each linking its decoder and the indexes that decoder
//! reads alone. A decoder's state is the first four state bytes, in
//! the layout of its `to_bytes`; there is no BOM to strip.

use torajs_anyvalue::nanbox::AnyValue;
use torajs_encoding::big5::Big5Decoder;
use torajs_encoding::euc_jp::EucJpDecoder;
use torajs_encoding::euc_kr::EucKrDecoder;
use torajs_encoding::gb18030::Gb18030Decoder;
use torajs_encoding::iso_2022_jp::Iso2022JpDecoder;
use torajs_encoding::shift_jis::ShiftJisDecoder;
use torajs_encoding::{Encoding, Family};

use crate::{Run, decode_framed};

/// The step of a decoder type over its four state cells.
macro_rules! step {
    ($decoder:ty) => {
        &mut |cells: &mut [u8], bytes: &[u8], last, fatal, out: &mut Vec<u8>| {
            let mut d = <$decoder>::from_bytes([cells[0], cells[1], cells[2], cells[3]]);
            let r = d.decode(bytes, last, fatal, out);
            cells[..4].copy_from_slice(&d.to_bytes());
            r
        }
    };
}

/// One kernel per multi-byte encoding, named after it.
macro_rules! cjk_kernels {
    ($($sym:ident $decoder:ty, $name:literal;)*) => {$(
        #[doc = concat!("`decode` of a ", $name, " decoder.")]
        ///
        /// # Safety
        /// As torajs-text-codec's `__torajs_text_decode`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $sym(input: AnyValue, state: AnyValue, flags: f64) -> *mut u8 {
            unsafe { decode_framed(input, state, flags, $name, false, step!($decoder)) }
        }
    )*};
}

cjk_kernels! {
    __torajs_text_decode_gbk Gb18030Decoder, "gbk";
    __torajs_text_decode_gb18030 Gb18030Decoder, "gb18030";
    __torajs_text_decode_big5 Big5Decoder, "big5";
    __torajs_text_decode_euc_jp EucJpDecoder, "euc-jp";
    __torajs_text_decode_iso_2022_jp Iso2022JpDecoder, "iso-2022-jp";
    __torajs_text_decode_shift_jis ShiftJisDecoder, "shift_jis";
    __torajs_text_decode_euc_kr EucKrDecoder, "euc-kr";
}

/// `decode` of a decoder of the multi-byte encoding `e`, whose
/// lowercase name is `name`; `None` for an encoding of another family.
///
/// # Safety
/// As torajs-text-codec's `__torajs_text_decode`.
pub(crate) unsafe fn decode_multi_byte(
    input: AnyValue,
    state: AnyValue,
    flags: f64,
    e: Encoding,
    name: &str,
) -> Option<*mut u8> {
    let step: Run<'_> = match e.family() {
        Family::Gb18030 => step!(Gb18030Decoder),
        Family::Big5 => step!(Big5Decoder),
        Family::EucJp => step!(EucJpDecoder),
        Family::Iso2022Jp => step!(Iso2022JpDecoder),
        Family::ShiftJis => step!(ShiftJisDecoder),
        Family::EucKr => step!(EucKrDecoder),
        _ => return None,
    };
    Some(unsafe { decode_framed(input, state, flags, name, false, step) })
}
