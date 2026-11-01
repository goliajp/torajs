//! One usage constraint of a trust settings array, read from its
//! dictionary with the four CoreFoundation calls the reading needs.

use core::ffi::CStr;

use super::{Api, CFIndex, CFTypeRef, Error, Owned};
use crate::trust_settings::Constraint;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT64_TYPE: CFIndex = 4;

// the dictionary keys and the policy name a constraint is read with
pub(super) struct Keys<'a> {
    policy_name: Owned<'a>,
    ssl_server: Owned<'a>,
    result: Owned<'a>,
}

impl Api {
    fn string(&self, s: &CStr) -> Result<Owned<'_>, Error> {
        // SAFETY: the default allocator, a NUL-terminated UTF-8 string
        let p = unsafe {
            (self.create_string)(core::ptr::null(), s.as_ptr(), K_CF_STRING_ENCODING_UTF8)
        };
        if p.is_null() {
            return Err(Error::Key);
        }
        Ok(Owned(p, self))
    }

    pub(super) fn keys(&self) -> Result<Keys<'_>, Error> {
        Ok(Keys {
            policy_name: self.string(c"kSecTrustSettingsPolicyName")?,
            ssl_server: self.string(c"sslServer")?,
            result: self.string(c"kSecTrustSettingsResult")?,
        })
    }

    // one usage constraint, `None` when it cannot be read
    pub(super) fn constraint(&self, dict: CFTypeRef, keys: &Keys<'_>) -> Option<Constraint> {
        if dict.is_null() {
            return None;
        }
        // SAFETY: a constraint dictionary of a live trust settings array and a
        // live CFString key; the value is borrowed from the dictionary
        let name = unsafe { (self.dictionary_get)(dict, keys.policy_name.0) };
        // SAFETY: two live CoreFoundation objects
        let tls = name.is_null() || unsafe { (self.equal)(name, keys.ssl_server.0) } != 0;
        // SAFETY: as above
        let number = unsafe { (self.dictionary_get)(dict, keys.result.0) };
        let result = if number.is_null() {
            None
        } else {
            let mut v: i64 = 0;
            // SAFETY: the result value is a CFNumber (SecTrustSettings.h) and
            // `v` holds a kCFNumberSInt64Type
            let exact =
                unsafe { (self.number_get)(number, K_CF_NUMBER_SINT64_TYPE, (&raw mut v).cast()) };
            if exact == 0 {
                return None;
            }
            Some(v)
        };
        Some(if tls {
            Constraint::tls_server(result)
        } else {
            Constraint::other_policy(result)
        })
    }
}

#[cfg(test)]
mod tests {
    use core::ffi::c_void;

    use super::super::{Api, CFIndex, CFTypeRef, Owned, open, sym};
    use crate::trust_settings::Constraint;

    type CreateNumber = unsafe extern "C" fn(CFTypeRef, CFIndex, *const c_void) -> CFTypeRef;
    type CreateDictionary = unsafe extern "C" fn(
        CFTypeRef,
        *const CFTypeRef,
        *const CFTypeRef,
        CFIndex,
        *const c_void,
        *const c_void,
    ) -> CFTypeRef;

    // builds the dictionaries with calls the crate itself never makes
    struct Build {
        number: CreateNumber,
        dictionary: CreateDictionary,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    }

    impl Build {
        fn new() -> Build {
            let cf = open(c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
                .unwrap();
            // SAFETY: the named exports, with the CFNumber.h / CFDictionary.h
            // prototypes; the callbacks are data symbols used by address
            unsafe {
                Build {
                    number: core::mem::transmute::<*mut c_void, CreateNumber>(
                        sym(cf, c"CFNumberCreate").unwrap(),
                    ),
                    dictionary: core::mem::transmute::<*mut c_void, CreateDictionary>(
                        sym(cf, c"CFDictionaryCreate").unwrap(),
                    ),
                    key_callbacks: sym(cf, c"kCFTypeDictionaryKeyCallBacks").unwrap(),
                    value_callbacks: sym(cf, c"kCFTypeDictionaryValueCallBacks").unwrap(),
                }
            }
        }

        fn i64<'a>(&self, api: &'a Api, v: i64) -> Owned<'a> {
            // SAFETY: kCFNumberSInt64Type and a pointer to an i64
            Owned(
                unsafe { (self.number)(core::ptr::null(), 4, (&raw const v).cast()) },
                api,
            )
        }

        fn f64<'a>(&self, api: &'a Api, v: f64) -> Owned<'a> {
            // SAFETY: kCFNumberFloat64Type and a pointer to an f64
            Owned(
                unsafe { (self.number)(core::ptr::null(), 6, (&raw const v).cast()) },
                api,
            )
        }

        fn dict<'a>(&self, api: &'a Api, pairs: &[(&Owned<'_>, &Owned<'_>)]) -> Owned<'a> {
            let keys: std::vec::Vec<CFTypeRef> = pairs.iter().map(|p| p.0.0).collect();
            let values: std::vec::Vec<CFTypeRef> = pairs.iter().map(|p| p.1.0).collect();
            let n = CFIndex::try_from(keys.len()).unwrap();
            // SAFETY: two arrays of `n` live objects and the CFType callbacks,
            // which retain them
            let d = unsafe {
                (self.dictionary)(
                    core::ptr::null(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    n,
                    self.key_callbacks,
                    self.value_callbacks,
                )
            };
            Owned(d, api)
        }
    }

    #[test]
    fn reads_policy_name_and_result() {
        let api = Api::resolve().unwrap();
        let keys = api.keys().unwrap();
        let b = Build::new();
        let ssl = api.string(c"sslServer").unwrap();
        let code_sign = api.string(c"codeSign").unwrap();
        let deny = b.i64(&api, 3);
        let read = |d: &Owned<'_>| api.constraint(d.0, &keys);

        assert_eq!(read(&b.dict(&api, &[])), Some(Constraint::tls_server(None)));
        let d = b.dict(&api, &[(&keys.policy_name, &ssl), (&keys.result, &deny)]);
        assert_eq!(read(&d), Some(Constraint::tls_server(Some(3))));
        let d = b.dict(
            &api,
            &[(&keys.policy_name, &code_sign), (&keys.result, &deny)],
        );
        assert_eq!(read(&d), Some(Constraint::other_policy(Some(3))));
        let d = b.dict(&api, &[(&keys.result, &b.i64(&api, 2))]);
        assert_eq!(read(&d), Some(Constraint::tls_server(Some(2))));
        // a result that is not an integer cannot be read
        let d = b.dict(&api, &[(&keys.result, &b.f64(&api, 1.5))]);
        assert_eq!(read(&d), None);
        assert_eq!(api.constraint(core::ptr::null(), &keys), None);
    }
}
