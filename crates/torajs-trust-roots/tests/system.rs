//! The host's own root store. Ignored by default, since the result
//! depends on the machine:
//! `cargo test -p torajs-trust-roots --test system -- --ignored --nocapture`

#[cfg(target_os = "linux")]
mod linux {
    use std::os::unix::ffi::OsStrExt;

    use torajs_trust_roots::{DerSet, Fs, FsError, linux, pem};

    struct StdFs;

    fn path(p: &[u8]) -> &std::path::Path {
        std::path::Path::new(std::ffi::OsStr::from_bytes(p))
    }

    fn error(e: &std::io::Error) -> FsError {
        match e.kind() {
            std::io::ErrorKind::NotFound => FsError::NotFound,
            _ => FsError::Other,
        }
    }

    impl Fs for StdFs {
        fn read_file(&mut self, p: &[u8], out: &mut Vec<u8>) -> Result<(), FsError> {
            out.extend_from_slice(&std::fs::read(path(p)).map_err(|e| error(&e))?);
            Ok(())
        }

        fn read_dir(&mut self, p: &[u8], entry: &mut dyn FnMut(&[u8])) -> Result<(), FsError> {
            for e in std::fs::read_dir(path(p)).map_err(|e| error(&e))? {
                entry(e.map_err(|e| error(&e))?.file_name().as_bytes());
            }
            Ok(())
        }
    }

    #[test]
    #[ignore = "reads the host's root store"]
    fn debian_bundle() {
        let bundle = b"/etc/ssl/certs/ca-certificates.crt";
        let text = std::fs::read(path(bundle)).unwrap();
        let begins = String::from_utf8_lossy(&text)
            .matches("-----BEGIN CERTIFICATE-----")
            .count();
        let mut ders = Vec::new();
        let blocks = pem::decode(&text, &mut |der| ders.push(der.to_vec()));
        assert_eq!(blocks, begins);

        let mut only_file = DerSet::new();
        linux::load(
            &mut StdFs,
            Some(bundle),
            Some(b"/nonexistent"),
            &mut only_file,
        );
        let mut probed = DerSet::new();
        linux::load(&mut StdFs, None, None, &mut probed);
        println!(
            "bundle blocks {blocks}, distinct {}, probed with directories {}",
            only_file.len(),
            probed.len()
        );
        assert!(blocks > 0);
        // the directories hold the bundle's certificates again, and maybe more
        assert!(only_file.iter().all(|der| probed.contains(der)));
        let out = std::env::var_os("TRUST_ROOTS_DUMP");
        if let Some(dir) = out {
            for (i, der) in probed.iter().enumerate() {
                std::fs::write(std::path::Path::new(&dir).join(format!("{i:04}.der")), der)
                    .unwrap();
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "reads the host's root store"]
fn macos_domains() {
    let roots = torajs_trust_roots::darwin::load().unwrap();
    println!("trusted roots {}", roots.len());
    assert!(!roots.is_empty());
    if let Some(dir) = std::env::var_os("TRUST_ROOTS_DUMP") {
        for (i, der) in roots.iter().enumerate() {
            std::fs::write(std::path::Path::new(&dir).join(format!("{i:04}.der")), der).unwrap();
        }
    }
}
