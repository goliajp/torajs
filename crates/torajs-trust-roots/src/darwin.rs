//! Trusted roots from the macOS trust settings of the user, admin and
//! system domains, decided as [`trust_settings`](crate::trust_settings)
//! describes.
//!
//! The Security and CoreFoundation frameworks are opened with `dlopen`
//! when [`load`] runs, not linked: a program that never loads roots never
//! maps them.
//!
//! Each usage constraint of a trust settings array is read as
//! security-framework reads it for rustls-native-certs: it applies to TLS
//! server authentication unless its `kSecTrustSettingsPolicyName` names
//! another policy than `sslServer`, and its `kSecTrustSettingsResult` is
//! an integer when present. A null entry in the array, or a result that
//! is not an integer, makes the settings [`Settings::Unread`], which
//! refuses the certificate.
//!
//! ```no_run
//! let roots = torajs_trust_roots::darwin::load()?;
//! assert!(!roots.is_empty());
//! # Ok::<(), torajs_trust_roots::darwin::Error>(())
//! ```

// the twelve Security / CoreFoundation symbols below are the complete
// approved exception set; adding one needs a new approval
#![allow(unsafe_code)]

use core::ffi::{CStr, c_char, c_void};
use core::fmt;

use alloc::vec::Vec;

use crate::DerSet;
use crate::trust_settings::{Constraint, Decision, Merge, Settings};

mod constraint;
use constraint::Keys;

type CFTypeRef = *const c_void;
type CFIndex = isize;
type OSStatus = i32;

const ERR_SEC_NO_TRUST_SETTINGS: OSStatus = -25263;
const ERR_SEC_ITEM_NOT_FOUND: OSStatus = -25300;

// kSecTrustSettingsDomainUser, ...Admin, ...System
const DOMAINS: [u32; 3] = [0, 1, 2];

const RTLD_LAZY: i32 = 0x1;

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

type CopyCertificates = unsafe extern "C" fn(u32, *mut CFTypeRef) -> OSStatus;
type CopyTrustSettings = unsafe extern "C" fn(CFTypeRef, u32, *mut CFTypeRef) -> OSStatus;
type CopyData = unsafe extern "C" fn(CFTypeRef) -> CFTypeRef;
type GetCount = unsafe extern "C" fn(CFTypeRef) -> CFIndex;
type GetValue = unsafe extern "C" fn(CFTypeRef, CFIndex) -> CFTypeRef;
type GetBytePtr = unsafe extern "C" fn(CFTypeRef) -> *const u8;
type Release = unsafe extern "C" fn(CFTypeRef);
type CreateString = unsafe extern "C" fn(CFTypeRef, *const c_char, u32) -> CFTypeRef;
type DictionaryGet = unsafe extern "C" fn(CFTypeRef, CFTypeRef) -> CFTypeRef;
type NumberGet = unsafe extern "C" fn(CFTypeRef, CFIndex, *mut c_void) -> u8;
type Equal = unsafe extern "C" fn(CFTypeRef, CFTypeRef) -> u8;

struct Api {
    copy_certificates: CopyCertificates,
    copy_trust_settings: CopyTrustSettings,
    copy_data: CopyData,
    array_count: GetCount,
    array_value: GetValue,
    data_ptr: GetBytePtr,
    data_len: GetCount,
    release: Release,
    create_string: CreateString,
    dictionary_get: DictionaryGet,
    number_get: NumberGet,
    equal: Equal,
}

/// Why the roots could not be loaded.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Error {
    /// `dlopen` failed for the Security or CoreFoundation framework.
    Open,
    /// A symbol is missing from the frameworks.
    Symbol,
    /// `SecTrustSettingsCopyCertificates` failed with this status for a
    /// domain, other than for having no trust settings.
    Status(i32),
    /// A certificate of a domain's trust settings has no DER encoding, so
    /// a setting that refuses it could not be applied.
    Certificate,
    /// A key for reading the trust settings dictionaries could not be
    /// created.
    Key,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Open => f.write_str("cannot open the Security framework"),
            Error::Symbol => f.write_str("a Security framework symbol is missing"),
            Error::Status(s) => write!(f, "SecTrustSettingsCopyCertificates failed: {s}"),
            Error::Certificate => f.write_str("a trusted certificate has no DER encoding"),
            Error::Key => f.write_str("cannot create a trust settings key"),
        }
    }
}

impl core::error::Error for Error {}

fn open(path: &CStr) -> Result<*mut c_void, Error> {
    // SAFETY: a NUL-terminated path and a valid mode
    let handle = unsafe { dlopen(path.as_ptr(), RTLD_LAZY) };
    if handle.is_null() {
        return Err(Error::Open);
    }
    Ok(handle)
}

fn sym(handle: *mut c_void, name: &CStr) -> Result<*mut c_void, Error> {
    // SAFETY: a handle from dlopen and a NUL-terminated name
    let p = unsafe { dlsym(handle, name.as_ptr()) };
    if p.is_null() {
        return Err(Error::Symbol);
    }
    Ok(p)
}

impl Api {
    fn resolve() -> Result<Api, Error> {
        let sec = open(c"/System/Library/Frameworks/Security.framework/Security")?;
        let cf = open(c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")?;
        macro_rules! cast {
            ($t:ty, $p:expr) => {
                core::mem::transmute::<*mut c_void, $t>($p)
            };
        }
        // SAFETY: each pointer is the named export, whose C prototype in
        // SecTrustSettings.h, SecCertificate.h, CFArray.h, CFData.h,
        // CFString.h, CFDictionary.h, CFNumber.h or CFBase.h is the
        // function type it is cast to
        unsafe {
            Ok(Api {
                copy_certificates: cast!(
                    CopyCertificates,
                    sym(sec, c"SecTrustSettingsCopyCertificates")?
                ),
                copy_trust_settings: cast!(
                    CopyTrustSettings,
                    sym(sec, c"SecTrustSettingsCopyTrustSettings")?
                ),
                copy_data: cast!(CopyData, sym(sec, c"SecCertificateCopyData")?),
                array_count: cast!(GetCount, sym(cf, c"CFArrayGetCount")?),
                array_value: cast!(GetValue, sym(cf, c"CFArrayGetValueAtIndex")?),
                data_ptr: cast!(GetBytePtr, sym(cf, c"CFDataGetBytePtr")?),
                data_len: cast!(GetCount, sym(cf, c"CFDataGetLength")?),
                release: cast!(Release, sym(cf, c"CFRelease")?),
                create_string: cast!(CreateString, sym(cf, c"CFStringCreateWithCString")?),
                dictionary_get: cast!(DictionaryGet, sym(cf, c"CFDictionaryGetValue")?),
                number_get: cast!(NumberGet, sym(cf, c"CFNumberGetValue")?),
                equal: cast!(Equal, sym(cf, c"CFEqual")?),
            })
        }
    }
}

// a CoreFoundation object this module owns (from a Copy function)
struct Owned<'a>(CFTypeRef, &'a Api);

impl Drop for Owned<'_> {
    fn drop(&mut self) {
        // SAFETY: a non-null object returned by a Copy function, released once
        unsafe { (self.1.release)(self.0) }
    }
}

impl Api {
    fn array<'a>(&'a self, array: &Owned<'_>) -> impl Iterator<Item = CFTypeRef> + 'a {
        let a = array.0;
        // SAFETY: `a` is a live CFArray
        let n = unsafe { (self.array_count)(a) };
        // SAFETY: an index below the count
        (0..n).map(move |i| unsafe { (self.array_value)(a, i) })
    }

    fn certificate_der(&self, cert: CFTypeRef) -> Option<Owned<'_>> {
        // SAFETY: `cert` is a SecCertificate from a live array
        let data = unsafe { (self.copy_data)(cert) };
        (!data.is_null()).then_some(Owned(data, self))
    }

    fn bytes<'d>(&self, data: &'d Owned<'_>) -> &'d [u8] {
        // SAFETY: a live CFData; its bytes stay valid while it is owned
        unsafe {
            let len = usize::try_from((self.data_len)(data.0)).unwrap_or(0);
            let ptr = (self.data_ptr)(data.0);
            if ptr.is_null() || len == 0 {
                return &[];
            }
            core::slice::from_raw_parts(ptr, len)
        }
    }

    fn settings(&self, cert: CFTypeRef, domain: u32, keys: &Keys<'_>) -> Decision {
        let mut out: CFTypeRef = core::ptr::null();
        // SAFETY: a live SecCertificate and a valid out pointer
        let status = unsafe { (self.copy_trust_settings)(cert, domain, &mut out) };
        if status == ERR_SEC_ITEM_NOT_FOUND {
            return Settings::Absent.decide();
        }
        if status != 0 || out.is_null() {
            return Settings::Unread.decide();
        }
        let array = Owned(out, self);
        let constraints: Option<Vec<Constraint>> = self
            .array(&array)
            .map(|dict| self.constraint(dict, keys))
            .collect();
        match constraints {
            Some(c) => Settings::Constraints(&c).decide(),
            None => Settings::Unread.decide(),
        }
    }
}

/// The trusted roots of the user, admin and system trust domains, as DER
/// in the order first decided.
///
/// # Errors
///
/// [`Error::Open`] or [`Error::Symbol`] when the frameworks cannot be
/// used, [`Error::Status`] when a domain's certificates cannot be listed,
/// [`Error::Certificate`] when one of them cannot be read, [`Error::Key`]
/// when the dictionary keys cannot be created. Any of these
/// fails the whole load rather than dropping a domain, since a dropped
/// domain could have refused a root that a later one trusts.
pub fn load() -> Result<DerSet, Error> {
    let api = Api::resolve()?;
    let keys = api.keys()?;
    let mut merge = Merge::new();
    for domain in DOMAINS {
        let mut certs: CFTypeRef = core::ptr::null();
        // SAFETY: a valid domain and out pointer
        let status = unsafe { (api.copy_certificates)(domain, &mut certs) };
        if status == ERR_SEC_NO_TRUST_SETTINGS {
            continue;
        }
        if status != 0 || certs.is_null() {
            return Err(Error::Status(status));
        }
        let certs = Owned(certs, &api);
        for cert in api.array(&certs) {
            // an unreadable certificate fails the load: skipping it would let
            // a later domain trust a root this domain refuses
            let Some(data) = api.certificate_der(cert) else {
                return Err(Error::Certificate);
            };
            let der = api.bytes(&data);
            if der.is_empty() {
                return Err(Error::Certificate);
            }
            if merge.is_decided(der) {
                continue;
            }
            merge.offer(der, api.settings(cert, domain, &keys));
        }
    }
    Ok(merge.into_trusted())
}
