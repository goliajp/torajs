//! `write_executable`: what replaces the target, what is written in
//! place, and what is left behind on failure.

use crate::util::{create_executable, replace_by_rename, write_executable};
use std::fs;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-wexec-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn mode(p: &Path) -> u32 {
    fs::metadata(p).unwrap().permissions().mode() & 0o7777
}

fn leftovers(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tr-tmp-"))
        .collect()
}

fn set_mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

#[test]
fn a_new_target_is_created_executable() {
    let dir = scratch("new");
    let out = dir.join("a");
    write_executable(&out, b"one").unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"one");
    assert_eq!(mode(&out), 0o755);
    assert!(leftovers(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_existing_target_is_replaced_by_a_new_inode() {
    let dir = scratch("replace");
    let out = dir.join("a");
    fs::write(&out, b"old").unwrap();
    set_mode(&out, 0o600);
    let before = fs::metadata(&out).unwrap().ino();
    write_executable(&out, b"new").unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"new");
    assert_eq!(mode(&out), 0o755);
    assert_ne!(fs::metadata(&out).unwrap().ino(), before);
    assert!(leftovers(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_read_only_target_in_a_writable_directory_is_replaced() {
    let dir = scratch("readonly");
    let out = dir.join("a");
    fs::write(&out, b"old").unwrap();
    set_mode(&out, 0o444);
    write_executable(&out, b"new").unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"new");
    assert_eq!(mode(&out), 0o755);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn another_hard_link_keeps_the_old_bytes() {
    let dir = scratch("hardlink");
    let out = dir.join("a");
    let other = dir.join("b");
    fs::write(&out, b"old").unwrap();
    fs::hard_link(&out, &other).unwrap();
    write_executable(&out, b"new").unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"new");
    assert_eq!(fs::read(&other).unwrap(), b"old");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_unwritable_directory_falls_back_to_writing_in_place() {
    let dir = scratch("dir-ro");
    let out = dir.join("a");
    fs::write(&out, b"old").unwrap();
    set_mode(&out, 0o644);
    let before = fs::metadata(&out).unwrap().ino();
    set_mode(&dir, 0o555);
    let r = write_executable(&out, b"new");
    set_mode(&dir, 0o755);
    r.unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"new");
    assert_eq!(mode(&out), 0o755);
    assert_eq!(fs::metadata(&out).unwrap().ino(), before);
    assert!(leftovers(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_unwritable_directory_without_the_target_fails() {
    let dir = scratch("dir-ro-new");
    set_mode(&dir, 0o555);
    let r = write_executable(&dir.join("a"), b"new");
    set_mode(&dir, 0o755);
    assert_eq!(r.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    assert!(fs::read_dir(&dir).unwrap().next().is_none());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_device_target_is_written_in_place_without_chmod() {
    let null = Path::new("/dev/null");
    let before = fs::metadata(null).unwrap();
    write_executable(null, b"bytes").unwrap();
    let after = fs::metadata(null).unwrap();
    assert_eq!(after.mode(), before.mode());
    assert_eq!(after.ino(), before.ino());
    assert!(after.file_type().is_char_device());
}

#[test]
fn a_relative_symlink_stays_and_its_target_is_replaced() {
    let dir = scratch("link-rel");
    fs::create_dir(dir.join("sub")).unwrap();
    let real = dir.join("sub/real");
    fs::write(&real, b"old").unwrap();
    let link = dir.join("link");
    symlink("sub/real", &link).unwrap();
    write_executable(&link, b"new").unwrap();
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&real).unwrap(), b"new");
    assert_eq!(mode(&real), 0o755);
    assert!(leftovers(&dir).is_empty());
    assert!(leftovers(&dir.join("sub")).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_chain_of_symlinks_is_followed_to_its_end() {
    let dir = scratch("link-chain");
    let real = dir.join("real");
    fs::write(&real, b"old").unwrap();
    symlink(&real, dir.join("b")).unwrap();
    symlink("b", dir.join("a")).unwrap();
    write_executable(&dir.join("a"), b"new").unwrap();
    for l in ["a", "b"] {
        let m = fs::symlink_metadata(dir.join(l)).unwrap();
        assert!(m.file_type().is_symlink(), "{l}");
    }
    assert_eq!(fs::read(&real).unwrap(), b"new");
    assert_eq!(mode(&real), 0o755);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_dangling_symlink_creates_the_file_it_names() {
    let dir = scratch("link-dangling");
    let link = dir.join("link");
    symlink("real", &link).unwrap();
    write_executable(&link, b"new").unwrap();
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(dir.join("real")).unwrap(), b"new");
    assert_eq!(mode(&dir.join("real")), 0o755);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_symlink_loop_is_an_error() {
    let dir = scratch("link-loop");
    symlink("b", dir.join("a")).unwrap();
    symlink("a", dir.join("b")).unwrap();
    assert!(write_executable(&dir.join("a"), b"new").is_err());
    assert!(leftovers(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_directory_target_fails_and_leaves_nothing() {
    let dir = scratch("is-dir");
    let out = dir.join("a");
    fs::create_dir(&out).unwrap();
    assert!(write_executable(&out, b"new").is_err());
    assert!(out.is_dir());
    assert!(leftovers(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_parent_directory_fails() {
    let dir = scratch("no-parent");
    assert!(write_executable(&dir.join("none/a"), b"new").is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_exclusive_create_refuses_an_existing_file() {
    let dir = scratch("excl-file");
    let out = dir.join("a");
    fs::write(&out, b"old").unwrap();
    let r = create_executable(&out, b"new");
    assert_eq!(r.unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&out).unwrap(), b"old");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_exclusive_create_refuses_a_dangling_symlink() {
    let dir = scratch("excl-dangling");
    let link = dir.join("link");
    symlink("real", &link).unwrap();
    let r = create_executable(&link, b"new");
    assert_eq!(r.unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
    assert!(fs::symlink_metadata(dir.join("real")).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

// the way an exclusive create that lost the race continues
#[test]
fn the_rename_fallback_replaces_a_file_that_appeared() {
    let dir = scratch("rename-fallback");
    let out = dir.join("a");
    fs::write(&out, b"raced").unwrap();
    let before = fs::metadata(&out).unwrap().ino();
    replace_by_rename(&out, b"new").unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"new");
    assert_eq!(mode(&out), 0o755);
    assert_ne!(fs::metadata(&out).unwrap().ino(), before);
    assert!(leftovers(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_symlink_to_an_existing_file_is_replaced_by_rename() {
    let dir = scratch("link-existing");
    let real = dir.join("real");
    fs::write(&real, b"old").unwrap();
    let before = fs::metadata(&real).unwrap().ino();
    symlink(&real, dir.join("link")).unwrap();
    write_executable(&dir.join("link"), b"new").unwrap();
    assert_eq!(fs::read(&real).unwrap(), b"new");
    assert_ne!(fs::metadata(&real).unwrap().ino(), before);
    assert!(leftovers(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}
