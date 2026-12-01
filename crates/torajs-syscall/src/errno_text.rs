//! The text of each Linux error number, as glibc's `strerror` gives it,
//! for the static Linux target's `__xpg_strerror_r`. The numbers are
//! the generic Linux ones, shared by x86-64 and aarch64.

// entry n is the text of error n; an empty entry is a number Linux
// leaves unused
const TEXTS: &str = "Success\0\
Operation not permitted\0\
No such file or directory\0\
No such process\0\
Interrupted system call\0\
Input/output error\0\
No such device or address\0\
Argument list too long\0\
Exec format error\0\
Bad file descriptor\0\
No child processes\0\
Resource temporarily unavailable\0\
Cannot allocate memory\0\
Permission denied\0\
Bad address\0\
Block device required\0\
Device or resource busy\0\
File exists\0\
Invalid cross-device link\0\
No such device\0\
Not a directory\0\
Is a directory\0\
Invalid argument\0\
Too many open files in system\0\
Too many open files\0\
Inappropriate ioctl for device\0\
Text file busy\0\
File too large\0\
No space left on device\0\
Illegal seek\0\
Read-only file system\0\
Too many links\0\
Broken pipe\0\
Numerical argument out of domain\0\
Numerical result out of range\0\
Resource deadlock avoided\0\
File name too long\0\
No locks available\0\
Function not implemented\0\
Directory not empty\0\
Too many levels of symbolic links\0\
\0\
No message of desired type\0\
Identifier removed\0\
Channel number out of range\0\
Level 2 not synchronized\0\
Level 3 halted\0\
Level 3 reset\0\
Link number out of range\0\
Protocol driver not attached\0\
No CSI structure available\0\
Level 2 halted\0\
Invalid exchange\0\
Invalid request descriptor\0\
Exchange full\0\
No anode\0\
Invalid request code\0\
Invalid slot\0\
\0\
Bad font file format\0\
Device not a stream\0\
No data available\0\
Timer expired\0\
Out of streams resources\0\
Machine is not on the network\0\
Package not installed\0\
Object is remote\0\
Link has been severed\0\
Advertise error\0\
Srmount error\0\
Communication error on send\0\
Protocol error\0\
Multihop attempted\0\
RFS specific error\0\
Bad message\0\
Value too large for defined data type\0\
Name not unique on network\0\
File descriptor in bad state\0\
Remote address changed\0\
Can not access a needed shared library\0\
Accessing a corrupted shared library\0\
.lib section in a.out corrupted\0\
Attempting to link in too many shared libraries\0\
Cannot exec a shared library directly\0\
Invalid or incomplete multibyte or wide character\0\
Interrupted system call should be restarted\0\
Streams pipe error\0\
Too many users\0\
Socket operation on non-socket\0\
Destination address required\0\
Message too long\0\
Protocol wrong type for socket\0\
Protocol not available\0\
Protocol not supported\0\
Socket type not supported\0\
Operation not supported\0\
Protocol family not supported\0\
Address family not supported by protocol\0\
Address already in use\0\
Cannot assign requested address\0\
Network is down\0\
Network is unreachable\0\
Network dropped connection on reset\0\
Software caused connection abort\0\
Connection reset by peer\0\
No buffer space available\0\
Transport endpoint is already connected\0\
Transport endpoint is not connected\0\
Cannot send after transport endpoint shutdown\0\
Too many references: cannot splice\0\
Connection timed out\0\
Connection refused\0\
Host is down\0\
No route to host\0\
Operation already in progress\0\
Operation now in progress\0\
Stale file handle\0\
Structure needs cleaning\0\
Not a XENIX named type file\0\
No XENIX semaphores available\0\
Is a named type file\0\
Remote I/O error\0\
Disk quota exceeded\0\
No medium found\0\
Wrong medium type\0\
Operation canceled\0\
Required key not available\0\
Key has expired\0\
Key has been revoked\0\
Key was rejected by service\0\
Owner died\0\
State not recoverable\0\
Operation not possible due to RF-kill\0\
Memory page has hardware error";

/// The text of error `errnum`; `None` for a number Linux does not use.
pub fn text(errnum: i32) -> Option<&'static str> {
    let n = usize::try_from(errnum).ok()?;
    TEXTS.split('\0').nth(n).filter(|t| !t.is_empty())
}

/// Why [`write_text`] did not write the whole text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    /// The number is not one Linux uses; `Unknown error <n>` was written.
    Unknown,
    /// The buffer is too small; the text was cut to fit.
    Truncated,
}

impl TextError {
    /// The error number `strerror_r` returns for this: `EINVAL` or
    /// `ERANGE`.
    pub const fn errno(self) -> i32 {
        match self {
            Self::Unknown => 22,
            Self::Truncated => 34,
        }
    }
}

/// Writes the text of `errnum` into `buf`, NUL-terminated, as POSIX's
/// `strerror_r` does: cut to fit when `buf` is too small, and
/// `Unknown error <n>` for a number with no text.
pub fn write_text(errnum: i32, buf: &mut [u8]) -> Result<(), TextError> {
    let mut out = Out {
        buf,
        len: 0,
        cut: false,
    };
    let known = match text(errnum) {
        Some(t) => {
            out.push(t.as_bytes());
            true
        }
        None => {
            out.push(b"Unknown error ");
            out.push_int(errnum);
            false
        }
    };
    let cut = out.finish();
    match (known, cut) {
        (false, _) => Err(TextError::Unknown),
        (true, true) => Err(TextError::Truncated),
        (true, false) => Ok(()),
    }
}

struct Out<'a> {
    buf: &'a mut [u8],
    len: usize,
    cut: bool,
}

impl Out<'_> {
    fn push(&mut self, bytes: &[u8]) {
        // one byte stays for the NUL
        let room = self.buf.len().saturating_sub(1).saturating_sub(self.len);
        let n = bytes.len().min(room);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        self.cut |= n < bytes.len();
    }

    fn push_int(&mut self, v: i32) {
        if v < 0 {
            self.push(b"-");
        }
        let mut digits = [0u8; 10];
        let mut i = digits.len();
        let mut u = v.unsigned_abs();
        loop {
            i -= 1;
            digits[i] = b'0' + (u % 10) as u8;
            u /= 10;
            if u == 0 {
                break;
            }
        }
        self.push(&digits[i..]);
    }

    /// Writes the NUL; whether anything was cut.
    fn finish(self) -> bool {
        match self.buf.get_mut(self.len) {
            Some(b) => {
                *b = 0;
                self.cut
            }
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(errnum: i32, len: usize) -> (Result<(), TextError>, Vec<u8>) {
        let mut buf = vec![0xffu8; len];
        let r = write_text(errnum, &mut buf);
        (r, buf)
    }

    #[test]
    fn every_number_up_to_133_but_41_and_58_has_a_text() {
        for n in 0..=133 {
            assert_eq!(text(n).is_none(), n == 41 || n == 58, "{n}");
        }
        assert_eq!(text(134), None);
        assert_eq!(text(-1), None);
    }

    #[test]
    fn texts_sit_at_their_numbers() {
        assert_eq!(text(0), Some("Success"));
        assert_eq!(text(2), Some("No such file or directory"));
        assert_eq!(text(40), Some("Too many levels of symbolic links"));
        assert_eq!(text(42), Some("No message of desired type"));
        assert_eq!(text(57), Some("Invalid slot"));
        assert_eq!(text(59), Some("Bad font file format"));
        assert_eq!(text(104), Some("Connection reset by peer"));
        assert_eq!(text(133), Some("Memory page has hardware error"));
    }

    #[test]
    fn a_known_number_is_written_with_its_nul() {
        let (r, buf) = written(2, 32);
        assert_eq!(r, Ok(()));
        assert_eq!(&buf[..26], b"No such file or directory\0");
    }

    #[test]
    fn a_short_buffer_gets_the_text_cut_and_erange() {
        let (r, buf) = written(2, 6);
        assert_eq!(r, Err(TextError::Truncated));
        assert_eq!(buf, b"No su\0");
        assert_eq!(TextError::Truncated.errno(), 34);
        assert_eq!(written(2, 0), (Err(TextError::Truncated), Vec::new()));
        // exactly the text and its NUL fits
        assert_eq!(written(2, 26).0, Ok(()));
    }

    #[test]
    fn an_unknown_number_is_named_with_einval() {
        let (r, buf) = written(41, 32);
        assert_eq!(r, Err(TextError::Unknown));
        assert_eq!(&buf[..17], b"Unknown error 41\0");
        let (_, buf) = written(-7, 32);
        assert_eq!(&buf[..17], b"Unknown error -7\0");
        let (_, buf) = written(i32::MIN, 32);
        assert_eq!(&buf[..26], b"Unknown error -2147483648\0");
        assert_eq!(TextError::Unknown.errno(), 22);
    }
}
