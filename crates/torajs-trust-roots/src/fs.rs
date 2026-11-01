//! The file system, as the caller supplies it.

use alloc::vec::Vec;
use core::fmt;

/// The file operations the Linux probe performs, supplied by the caller
/// so that the crate needs neither `std` nor a system call layer of its
/// own. Paths are the raw bytes of an absolute Unix path, without a
/// terminating NUL.
pub trait Fs {
    /// Appends the whole contents of the regular file at `path` to `out`.
    ///
    /// # Errors
    ///
    /// Any failure: the file is missing, unreadable, or a directory.
    /// The probe treats every error alike, as Go does, and moves on.
    fn read_file(&mut self, path: &[u8], out: &mut Vec<u8>) -> Result<(), FsError>;

    /// Calls `entry` with the name of every entry of the directory at
    /// `path`, other than `.` and `..`, in any order.
    ///
    /// # Errors
    ///
    /// Any failure to open or read the directory.
    fn read_dir(&mut self, path: &[u8], entry: &mut dyn FnMut(&[u8])) -> Result<(), FsError>;
}

/// Why a file or directory could not be read.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FsError {
    /// Nothing exists at the path.
    NotFound,
    /// Any other failure.
    Other,
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            FsError::NotFound => "no such file or directory",
            FsError::Other => "file system error",
        })
    }
}

impl core::error::Error for FsError {}
