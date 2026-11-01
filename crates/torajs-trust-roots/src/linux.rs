//! Root certificates from PEM files, where Go's `crypto/x509` looks for
//! them on Linux (`root_linux.go`, `root_unix.go`).
//!
//! 1. Files: the value of `SSL_CERT_FILE` if it is set and non-empty,
//!    otherwise [`CERT_FILES`]; the first one that can be read is
//!    decoded and the rest are not read.
//! 2. Directories: the `:`-separated list in `SSL_CERT_DIR` if it is set
//!    and non-empty, otherwise [`CERT_DIRS`]; every entry of every one
//!    that can be read is read and decoded.
//!
//! Go skips directory entries that are symbolic links within the same
//! directory, which on most distributions are the `<hash>.0` names for
//! the certificates next to them; here the result is deduplicated by DER
//! bytes instead, which leaves the same set without a `readlink`.

use alloc::vec::Vec;

use crate::{DerSet, Fs, pem};

/// The bundle files probed in order when `SSL_CERT_FILE` is not set.
pub const CERT_FILES: [&[u8]; 6] = [
    // Debian, Ubuntu, Gentoo, Arch
    b"/etc/ssl/certs/ca-certificates.crt",
    // Fedora, RHEL 6
    b"/etc/pki/tls/certs/ca-bundle.crt",
    // openSUSE
    b"/etc/ssl/ca-bundle.pem",
    // OpenELEC
    b"/etc/pki/tls/cacert.pem",
    // CentOS, RHEL 7
    b"/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    // Alpine
    b"/etc/ssl/cert.pem",
];

/// The certificate directories read when `SSL_CERT_DIR` is not set.
pub const CERT_DIRS: [&[u8]; 2] = [
    // SLES 10, SLES 11
    b"/etc/ssl/certs",
    // Fedora, RHEL
    b"/etc/pki/tls/certs",
];

/// Adds to `roots` the certificates of the first readable bundle file and
/// of every file in the certificate directories, given the values of the
/// environment variables `SSL_CERT_FILE` and `SSL_CERT_DIR` (`None` when
/// unset). Returns how many certificates were new to `roots`.
///
/// ```
/// use torajs_trust_roots::{DerSet, Fs, FsError, linux};
///
/// struct OneFile;
///
/// impl Fs for OneFile {
///     fn read_file(&mut self, path: &[u8], out: &mut Vec<u8>) -> Result<(), FsError> {
///         if path != b"/opt/roots.pem" {
///             return Err(FsError::NotFound);
///         }
///         out.extend_from_slice(b"-----BEGIN CERTIFICATE-----\nMAA=\n-----END CERTIFICATE-----\n");
///         Ok(())
///     }
///
///     fn read_dir(&mut self, _: &[u8], _: &mut dyn FnMut(&[u8])) -> Result<(), FsError> {
///         Err(FsError::NotFound)
///     }
/// }
///
/// let mut roots = DerSet::new();
/// assert_eq!(linux::load(&mut OneFile, Some(b"/opt/roots.pem"), None, &mut roots), 1);
/// assert_eq!(roots.iter().collect::<Vec<_>>(), [&[0x30, 0x00][..]]);
/// ```
pub fn load(
    fs: &mut dyn Fs,
    cert_file: Option<&[u8]>,
    cert_dir: Option<&[u8]>,
    roots: &mut DerSet,
) -> usize {
    let before = roots.len();
    let mut text = Vec::new();
    let one;
    let files: &[&[u8]] = match cert_file.filter(|f| !f.is_empty()) {
        Some(file) => {
            one = [file];
            &one
        }
        None => &CERT_FILES,
    };
    for file in files {
        text.clear();
        if fs.read_file(file, &mut text).is_ok() {
            add(&text, roots);
            break;
        }
    }
    let mut dirs: Vec<&[u8]> = match cert_dir.filter(|d| !d.is_empty()) {
        Some(list) => list.split(|&b| b == b':').collect(),
        None => CERT_DIRS.to_vec(),
    };
    dirs.retain(|d| !d.is_empty());
    let mut names: Vec<Vec<u8>> = Vec::new();
    let mut path = Vec::new();
    for dir in dirs {
        names.clear();
        if fs
            .read_dir(dir, &mut |name| names.push(name.to_vec()))
            .is_err()
        {
            continue;
        }
        for name in &names {
            path.clear();
            path.extend_from_slice(dir);
            path.push(b'/');
            path.extend_from_slice(name);
            text.clear();
            if fs.read_file(&path, &mut text).is_ok() {
                add(&text, roots);
            }
        }
    }
    roots.len() - before
}

fn add(text: &[u8], roots: &mut DerSet) {
    pem::decode(text, &mut |der| {
        roots.insert(der);
    });
}

#[cfg(test)]
mod tests {
    use super::{CERT_FILES, load};
    use crate::{DerSet, Fs, FsError};
    use std::collections::BTreeMap;
    use std::vec::Vec;

    // directories hold their entries' names separated by '\n'
    #[derive(Default)]
    struct MemFs {
        files: BTreeMap<Vec<u8>, Vec<u8>>,
        dirs: BTreeMap<Vec<u8>, Vec<u8>>,
        reads: Vec<Vec<u8>>,
    }

    impl MemFs {
        fn file(mut self, path: &str, body: &[u8]) -> Self {
            self.files.insert(path.as_bytes().to_vec(), body.to_vec());
            self
        }

        fn dir(mut self, path: &str, names: &str) -> Self {
            self.dirs
                .insert(path.as_bytes().to_vec(), names.as_bytes().to_vec());
            self
        }
    }

    impl Fs for MemFs {
        fn read_file(&mut self, path: &[u8], out: &mut Vec<u8>) -> Result<(), FsError> {
            self.reads.push(path.to_vec());
            let body = self.files.get(path).ok_or(FsError::NotFound)?;
            out.extend_from_slice(body);
            Ok(())
        }

        fn read_dir(&mut self, path: &[u8], entry: &mut dyn FnMut(&[u8])) -> Result<(), FsError> {
            let names = self.dirs.get(path).ok_or(FsError::NotFound)?;
            names.split(|&b| b == b'\n').for_each(entry);
            Ok(())
        }
    }

    fn pem(der: &[u8]) -> Vec<u8> {
        let b64: &[u8] = match der {
            b"foo" => b"Zm9v",
            b"bar" => b"YmFy",
            b"baz" => b"YmF6",
            _ => unreachable!(),
        };
        [
            &b"-----BEGIN CERTIFICATE-----\n"[..],
            b64,
            b"\n-----END CERTIFICATE-----\n",
        ]
        .concat()
    }

    fn run(fs: &mut MemFs, file: Option<&str>, dir: Option<&str>) -> Vec<Vec<u8>> {
        let mut roots = DerSet::new();
        let added = load(
            fs,
            file.map(str::as_bytes),
            dir.map(str::as_bytes),
            &mut roots,
        );
        assert_eq!(added, roots.len());
        roots.iter().map(<[u8]>::to_vec).collect()
    }

    #[test]
    fn first_readable_file_only() {
        let mut fs = MemFs::default()
            .file("/etc/ssl/ca-bundle.pem", &pem(b"foo"))
            .file("/etc/ssl/cert.pem", &pem(b"bar"));
        assert_eq!(run(&mut fs, None, None), [b"foo".to_vec()]);
        let probed: Vec<&[u8]> = fs.reads.iter().map(Vec::as_slice).collect();
        assert_eq!(probed, CERT_FILES[..3]);
        // a readable file without certificates still ends the probe
        let mut fs = MemFs::default()
            .file("/etc/ssl/certs/ca-certificates.crt", b"")
            .file("/etc/ssl/cert.pem", &pem(b"bar"));
        assert_eq!(run(&mut fs, None, None), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn environment_overrides() {
        let base = || {
            MemFs::default()
                .file("/etc/ssl/certs/ca-certificates.crt", &pem(b"foo"))
                .file("/x/roots.pem", &pem(b"bar"))
                .file("/a/1", &pem(b"baz"))
                .dir("/a", "1")
                .dir("/etc/ssl/certs", "2")
                .file("/etc/ssl/certs/2", &pem(b"foo"))
        };
        assert_eq!(
            run(&mut base(), Some("/x/roots.pem"), Some("/a")),
            [b"bar".to_vec(), b"baz".to_vec()]
        );
        // an unreadable SSL_CERT_FILE does not fall back to the defaults
        assert_eq!(
            run(&mut base(), Some("/missing"), Some("/a")),
            [b"baz".to_vec()]
        );
        // empty values count as unset; empty list items are skipped
        assert_eq!(run(&mut base(), Some(""), Some("")), [b"foo".to_vec()]);
        assert_eq!(
            run(&mut base(), None, Some(":/missing::/a:")),
            [b"foo".to_vec(), b"baz".to_vec()]
        );
    }

    #[test]
    fn directories_are_deduplicated() {
        let mut fs = MemFs::default()
            .file(
                "/etc/ssl/certs/ca-certificates.crt",
                &[pem(b"foo"), pem(b"bar")].concat(),
            )
            .dir("/etc/ssl/certs", "ca-certificates.crt\nfoo.pem\nabc.0\nsub")
            .file("/etc/ssl/certs/foo.pem", &pem(b"foo"))
            .file("/etc/ssl/certs/abc.0", &pem(b"foo"))
            .dir("/etc/pki/tls/certs", "baz.pem\nnotes.txt")
            .file("/etc/pki/tls/certs/baz.pem", &pem(b"baz"))
            .file("/etc/pki/tls/certs/notes.txt", b"not a certificate\n");
        assert_eq!(
            run(&mut fs, None, None),
            [b"foo".to_vec(), b"bar".to_vec(), b"baz".to_vec()]
        );
    }
}
