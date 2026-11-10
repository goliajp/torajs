// CODEGEN: tools/gen_tables.py over the WHATWG Encoding Standard's data
// files https://encoding.spec.whatwg.org/encodings.json and
// https://encoding.spec.whatwg.org/index-<name>.txt, then rustfmt; do not
// edit by hand.

//! The encodings of the Encoding Standard (§4) and their labels.

/// An encoding of the Encoding Standard, in the order of its table (§4.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Encoding {
    /// `UTF-8`
    Utf8,
    /// `IBM866`
    Ibm866,
    /// `ISO-8859-2`
    Iso8859_2,
    /// `ISO-8859-3`
    Iso8859_3,
    /// `ISO-8859-4`
    Iso8859_4,
    /// `ISO-8859-5`
    Iso8859_5,
    /// `ISO-8859-6`
    Iso8859_6,
    /// `ISO-8859-7`
    Iso8859_7,
    /// `ISO-8859-8`
    Iso8859_8,
    /// `ISO-8859-8-I`
    Iso8859_8I,
    /// `ISO-8859-10`
    Iso8859_10,
    /// `ISO-8859-13`
    Iso8859_13,
    /// `ISO-8859-14`
    Iso8859_14,
    /// `ISO-8859-15`
    Iso8859_15,
    /// `ISO-8859-16`
    Iso8859_16,
    /// `KOI8-R`
    Koi8R,
    /// `KOI8-U`
    Koi8U,
    /// `macintosh`
    Macintosh,
    /// `windows-874`
    Windows874,
    /// `windows-1250`
    Windows1250,
    /// `windows-1251`
    Windows1251,
    /// `windows-1252`
    Windows1252,
    /// `windows-1253`
    Windows1253,
    /// `windows-1254`
    Windows1254,
    /// `windows-1255`
    Windows1255,
    /// `windows-1256`
    Windows1256,
    /// `windows-1257`
    Windows1257,
    /// `windows-1258`
    Windows1258,
    /// `x-mac-cyrillic`
    XMacCyrillic,
    /// `GBK`
    Gbk,
    /// `gb18030`
    Gb18030,
    /// `Big5`
    Big5,
    /// `EUC-JP`
    EucJp,
    /// `ISO-2022-JP`
    Iso2022Jp,
    /// `Shift_JIS`
    ShiftJis,
    /// `EUC-KR`
    EucKr,
    /// `replacement`
    Replacement,
    /// `UTF-16BE`
    Utf16be,
    /// `UTF-16LE`
    Utf16le,
    /// `x-user-defined`
    XUserDefined,
}

impl Encoding {
    /// Every encoding, in discriminant order.
    pub const ALL: [Encoding; 40] = [
        Encoding::Utf8,
        Encoding::Ibm866,
        Encoding::Iso8859_2,
        Encoding::Iso8859_3,
        Encoding::Iso8859_4,
        Encoding::Iso8859_5,
        Encoding::Iso8859_6,
        Encoding::Iso8859_7,
        Encoding::Iso8859_8,
        Encoding::Iso8859_8I,
        Encoding::Iso8859_10,
        Encoding::Iso8859_13,
        Encoding::Iso8859_14,
        Encoding::Iso8859_15,
        Encoding::Iso8859_16,
        Encoding::Koi8R,
        Encoding::Koi8U,
        Encoding::Macintosh,
        Encoding::Windows874,
        Encoding::Windows1250,
        Encoding::Windows1251,
        Encoding::Windows1252,
        Encoding::Windows1253,
        Encoding::Windows1254,
        Encoding::Windows1255,
        Encoding::Windows1256,
        Encoding::Windows1257,
        Encoding::Windows1258,
        Encoding::XMacCyrillic,
        Encoding::Gbk,
        Encoding::Gb18030,
        Encoding::Big5,
        Encoding::EucJp,
        Encoding::Iso2022Jp,
        Encoding::ShiftJis,
        Encoding::EucKr,
        Encoding::Replacement,
        Encoding::Utf16be,
        Encoding::Utf16le,
        Encoding::XUserDefined,
    ];

    /// The encoding's name, as the standard spells it.
    pub const fn name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Ibm866 => "IBM866",
            Encoding::Iso8859_2 => "ISO-8859-2",
            Encoding::Iso8859_3 => "ISO-8859-3",
            Encoding::Iso8859_4 => "ISO-8859-4",
            Encoding::Iso8859_5 => "ISO-8859-5",
            Encoding::Iso8859_6 => "ISO-8859-6",
            Encoding::Iso8859_7 => "ISO-8859-7",
            Encoding::Iso8859_8 => "ISO-8859-8",
            Encoding::Iso8859_8I => "ISO-8859-8-I",
            Encoding::Iso8859_10 => "ISO-8859-10",
            Encoding::Iso8859_13 => "ISO-8859-13",
            Encoding::Iso8859_14 => "ISO-8859-14",
            Encoding::Iso8859_15 => "ISO-8859-15",
            Encoding::Iso8859_16 => "ISO-8859-16",
            Encoding::Koi8R => "KOI8-R",
            Encoding::Koi8U => "KOI8-U",
            Encoding::Macintosh => "macintosh",
            Encoding::Windows874 => "windows-874",
            Encoding::Windows1250 => "windows-1250",
            Encoding::Windows1251 => "windows-1251",
            Encoding::Windows1252 => "windows-1252",
            Encoding::Windows1253 => "windows-1253",
            Encoding::Windows1254 => "windows-1254",
            Encoding::Windows1255 => "windows-1255",
            Encoding::Windows1256 => "windows-1256",
            Encoding::Windows1257 => "windows-1257",
            Encoding::Windows1258 => "windows-1258",
            Encoding::XMacCyrillic => "x-mac-cyrillic",
            Encoding::Gbk => "GBK",
            Encoding::Gb18030 => "gb18030",
            Encoding::Big5 => "Big5",
            Encoding::EucJp => "EUC-JP",
            Encoding::Iso2022Jp => "ISO-2022-JP",
            Encoding::ShiftJis => "Shift_JIS",
            Encoding::EucKr => "EUC-KR",
            Encoding::Replacement => "replacement",
            Encoding::Utf16be => "UTF-16BE",
            Encoding::Utf16le => "UTF-16LE",
            Encoding::XUserDefined => "x-user-defined",
        }
    }

    /// The index a legacy single-byte encoding decodes with.
    pub fn single_byte_index(self) -> Option<&'static crate::single_byte::Index> {
        use crate::index::*;
        Some(match self {
            Encoding::Ibm866 => &IBM866,
            Encoding::Iso8859_2 => &ISO_8859_2,
            Encoding::Iso8859_3 => &ISO_8859_3,
            Encoding::Iso8859_4 => &ISO_8859_4,
            Encoding::Iso8859_5 => &ISO_8859_5,
            Encoding::Iso8859_6 => &ISO_8859_6,
            Encoding::Iso8859_7 => &ISO_8859_7,
            Encoding::Iso8859_8 => &ISO_8859_8,
            Encoding::Iso8859_8I => &ISO_8859_8,
            Encoding::Iso8859_10 => &ISO_8859_10,
            Encoding::Iso8859_13 => &ISO_8859_13,
            Encoding::Iso8859_14 => &ISO_8859_14,
            Encoding::Iso8859_15 => &ISO_8859_15,
            Encoding::Iso8859_16 => &ISO_8859_16,
            Encoding::Koi8R => &KOI8_R,
            Encoding::Koi8U => &KOI8_U,
            Encoding::Macintosh => &MACINTOSH,
            Encoding::Windows874 => &WINDOWS_874,
            Encoding::Windows1250 => &WINDOWS_1250,
            Encoding::Windows1251 => &WINDOWS_1251,
            Encoding::Windows1252 => &WINDOWS_1252,
            Encoding::Windows1253 => &WINDOWS_1253,
            Encoding::Windows1254 => &WINDOWS_1254,
            Encoding::Windows1255 => &WINDOWS_1255,
            Encoding::Windows1256 => &WINDOWS_1256,
            Encoding::Windows1257 => &WINDOWS_1257,
            Encoding::Windows1258 => &WINDOWS_1258,
            Encoding::XMacCyrillic => &X_MAC_CYRILLIC,
            _ => return None,
        })
    }
}

/// Every label, sorted, separated by single spaces.
pub(crate) const LABELS: &str = "\
866 ansi_x3.4-1968 arabic ascii asmo-708 big5 big5-hkscs chinese cn-big5 cp1250 cp1251 \
cp1252 cp1253 cp1254 cp1255 cp1256 cp1257 cp1258 cp819 cp866 csbig5 cseuckr \
cseucpkdfmtjapanese csgb2312 csibm866 csiso2022jp csiso2022kr csiso58gb231280 csiso88596e \
csiso88596i csiso88598e csiso88598i csisolatin1 csisolatin2 csisolatin3 csisolatin4 \
csisolatin5 csisolatin6 csisolatin9 csisolatinarabic csisolatincyrillic csisolatingreek \
csisolatinhebrew cskoi8r csksc56011987 csmacintosh csshiftjis csunicode cyrillic dos-874 \
ecma-114 ecma-118 elot_928 euc-jp euc-kr gb18030 gb2312 gb_2312 gb_2312-80 gbk greek \
greek8 hebrew hz-gb-2312 ibm819 ibm866 iso-10646-ucs-2 iso-2022-cn iso-2022-cn-ext \
iso-2022-jp iso-2022-kr iso-8859-1 iso-8859-10 iso-8859-11 iso-8859-13 iso-8859-14 \
iso-8859-15 iso-8859-16 iso-8859-2 iso-8859-3 iso-8859-4 iso-8859-5 iso-8859-6 \
iso-8859-6-e iso-8859-6-i iso-8859-7 iso-8859-8 iso-8859-8-e iso-8859-8-i iso-8859-9 \
iso-ir-100 iso-ir-101 iso-ir-109 iso-ir-110 iso-ir-126 iso-ir-127 iso-ir-138 iso-ir-144 \
iso-ir-148 iso-ir-149 iso-ir-157 iso-ir-58 iso8859-1 iso8859-10 iso8859-11 iso8859-13 \
iso8859-14 iso8859-15 iso8859-2 iso8859-3 iso8859-4 iso8859-5 iso8859-6 iso8859-7 \
iso8859-8 iso8859-9 iso88591 iso885910 iso885911 iso885913 iso885914 iso885915 iso88592 \
iso88593 iso88594 iso88595 iso88596 iso88597 iso88598 iso88599 iso_8859-1 iso_8859-15 \
iso_8859-1:1987 iso_8859-2 iso_8859-2:1987 iso_8859-3 iso_8859-3:1988 iso_8859-4 \
iso_8859-4:1988 iso_8859-5 iso_8859-5:1988 iso_8859-6 iso_8859-6:1987 iso_8859-7 \
iso_8859-7:1987 iso_8859-8 iso_8859-8:1988 iso_8859-9 iso_8859-9:1989 koi koi8 koi8-r \
koi8-ru koi8-u koi8_r korean ks_c_5601-1987 ks_c_5601-1989 ksc5601 ksc_5601 l1 l2 l3 l4 \
l5 l6 l9 latin1 latin2 latin3 latin4 latin5 latin6 logical mac macintosh ms932 ms_kanji \
replacement shift-jis shift_jis sjis sun_eu_greek tis-620 ucs-2 unicode unicode-1-1-utf-8 \
unicode11utf8 unicode20utf8 unicodefeff unicodefffe us-ascii utf-16 utf-16be utf-16le \
utf-8 utf8 visual windows-1250 windows-1251 windows-1252 windows-1253 windows-1254 \
windows-1255 windows-1256 windows-1257 windows-1258 windows-31j windows-874 windows-949 \
x-cp1250 x-cp1251 x-cp1252 x-cp1253 x-cp1254 x-cp1255 x-cp1256 x-cp1257 x-cp1258 x-euc-jp \
x-gbk x-mac-cyrillic x-mac-roman x-mac-ukrainian x-sjis x-unicode20utf8 x-user-defined \
x-x-big5";

/// The encoding of each label of [`LABELS`], in the same order.
pub(crate) const LABEL_ENCODINGS: [Encoding; 228] = [
    Encoding::Ibm866,
    Encoding::Windows1252,
    Encoding::Iso8859_6,
    Encoding::Windows1252,
    Encoding::Iso8859_6,
    Encoding::Big5,
    Encoding::Big5,
    Encoding::Gbk,
    Encoding::Big5,
    Encoding::Windows1250,
    Encoding::Windows1251,
    Encoding::Windows1252,
    Encoding::Windows1253,
    Encoding::Windows1254,
    Encoding::Windows1255,
    Encoding::Windows1256,
    Encoding::Windows1257,
    Encoding::Windows1258,
    Encoding::Windows1252,
    Encoding::Ibm866,
    Encoding::Big5,
    Encoding::EucKr,
    Encoding::EucJp,
    Encoding::Gbk,
    Encoding::Ibm866,
    Encoding::Iso2022Jp,
    Encoding::Replacement,
    Encoding::Gbk,
    Encoding::Iso8859_6,
    Encoding::Iso8859_6,
    Encoding::Iso8859_8,
    Encoding::Iso8859_8I,
    Encoding::Windows1252,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Windows1254,
    Encoding::Iso8859_10,
    Encoding::Iso8859_15,
    Encoding::Iso8859_6,
    Encoding::Iso8859_5,
    Encoding::Iso8859_7,
    Encoding::Iso8859_8,
    Encoding::Koi8R,
    Encoding::EucKr,
    Encoding::Macintosh,
    Encoding::ShiftJis,
    Encoding::Utf16le,
    Encoding::Iso8859_5,
    Encoding::Windows874,
    Encoding::Iso8859_6,
    Encoding::Iso8859_7,
    Encoding::Iso8859_7,
    Encoding::EucJp,
    Encoding::EucKr,
    Encoding::Gb18030,
    Encoding::Gbk,
    Encoding::Gbk,
    Encoding::Gbk,
    Encoding::Gbk,
    Encoding::Iso8859_7,
    Encoding::Iso8859_7,
    Encoding::Iso8859_8,
    Encoding::Replacement,
    Encoding::Windows1252,
    Encoding::Ibm866,
    Encoding::Utf16le,
    Encoding::Replacement,
    Encoding::Replacement,
    Encoding::Iso2022Jp,
    Encoding::Replacement,
    Encoding::Windows1252,
    Encoding::Iso8859_10,
    Encoding::Windows874,
    Encoding::Iso8859_13,
    Encoding::Iso8859_14,
    Encoding::Iso8859_15,
    Encoding::Iso8859_16,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Iso8859_5,
    Encoding::Iso8859_6,
    Encoding::Iso8859_6,
    Encoding::Iso8859_6,
    Encoding::Iso8859_7,
    Encoding::Iso8859_8,
    Encoding::Iso8859_8,
    Encoding::Iso8859_8I,
    Encoding::Windows1254,
    Encoding::Windows1252,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Iso8859_7,
    Encoding::Iso8859_6,
    Encoding::Iso8859_8,
    Encoding::Iso8859_5,
    Encoding::Windows1254,
    Encoding::EucKr,
    Encoding::Iso8859_10,
    Encoding::Gbk,
    Encoding::Windows1252,
    Encoding::Iso8859_10,
    Encoding::Windows874,
    Encoding::Iso8859_13,
    Encoding::Iso8859_14,
    Encoding::Iso8859_15,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Iso8859_5,
    Encoding::Iso8859_6,
    Encoding::Iso8859_7,
    Encoding::Iso8859_8,
    Encoding::Windows1254,
    Encoding::Windows1252,
    Encoding::Iso8859_10,
    Encoding::Windows874,
    Encoding::Iso8859_13,
    Encoding::Iso8859_14,
    Encoding::Iso8859_15,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Iso8859_5,
    Encoding::Iso8859_6,
    Encoding::Iso8859_7,
    Encoding::Iso8859_8,
    Encoding::Windows1254,
    Encoding::Windows1252,
    Encoding::Iso8859_15,
    Encoding::Windows1252,
    Encoding::Iso8859_2,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Iso8859_4,
    Encoding::Iso8859_5,
    Encoding::Iso8859_5,
    Encoding::Iso8859_6,
    Encoding::Iso8859_6,
    Encoding::Iso8859_7,
    Encoding::Iso8859_7,
    Encoding::Iso8859_8,
    Encoding::Iso8859_8,
    Encoding::Windows1254,
    Encoding::Windows1254,
    Encoding::Koi8R,
    Encoding::Koi8R,
    Encoding::Koi8R,
    Encoding::Koi8U,
    Encoding::Koi8U,
    Encoding::Koi8R,
    Encoding::EucKr,
    Encoding::EucKr,
    Encoding::EucKr,
    Encoding::EucKr,
    Encoding::EucKr,
    Encoding::Windows1252,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Windows1254,
    Encoding::Iso8859_10,
    Encoding::Iso8859_15,
    Encoding::Windows1252,
    Encoding::Iso8859_2,
    Encoding::Iso8859_3,
    Encoding::Iso8859_4,
    Encoding::Windows1254,
    Encoding::Iso8859_10,
    Encoding::Iso8859_8I,
    Encoding::Macintosh,
    Encoding::Macintosh,
    Encoding::ShiftJis,
    Encoding::ShiftJis,
    Encoding::Replacement,
    Encoding::ShiftJis,
    Encoding::ShiftJis,
    Encoding::ShiftJis,
    Encoding::Iso8859_7,
    Encoding::Windows874,
    Encoding::Utf16le,
    Encoding::Utf16le,
    Encoding::Utf8,
    Encoding::Utf8,
    Encoding::Utf8,
    Encoding::Utf16le,
    Encoding::Utf16be,
    Encoding::Windows1252,
    Encoding::Utf16le,
    Encoding::Utf16be,
    Encoding::Utf16le,
    Encoding::Utf8,
    Encoding::Utf8,
    Encoding::Iso8859_8,
    Encoding::Windows1250,
    Encoding::Windows1251,
    Encoding::Windows1252,
    Encoding::Windows1253,
    Encoding::Windows1254,
    Encoding::Windows1255,
    Encoding::Windows1256,
    Encoding::Windows1257,
    Encoding::Windows1258,
    Encoding::ShiftJis,
    Encoding::Windows874,
    Encoding::EucKr,
    Encoding::Windows1250,
    Encoding::Windows1251,
    Encoding::Windows1252,
    Encoding::Windows1253,
    Encoding::Windows1254,
    Encoding::Windows1255,
    Encoding::Windows1256,
    Encoding::Windows1257,
    Encoding::Windows1258,
    Encoding::EucJp,
    Encoding::Gbk,
    Encoding::XMacCyrillic,
    Encoding::Macintosh,
    Encoding::XMacCyrillic,
    Encoding::ShiftJis,
    Encoding::Utf8,
    Encoding::XUserDefined,
    Encoding::Big5,
];
