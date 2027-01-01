use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::spelling::{other_spelling, path_spelling_list, plain_spelling, tidy_path};

#[test]
fn other_spelling_means_the_same_but_never_reads_the_same() {
	for (name, value, spelled) in [
		("SSL_CERT_FILE", "/etc/x.crt", "//etc/x.crt"),
		("XDG_CONFIG_DIRS", "/etc/xdg:/x", "//etc/xdg:/x"),
		("NIX_CONFIG", "cores = 1", "cores = 1\n"),
		("NIX_REMOTE", "daemon", "daemon?"),
		("NIX_REMOTE", "ssh-ng://a?x=1", "ssh-ng://a?x=1&"),
		("NIX_SSHOPTS", "-v", "-v "),
		("https_proxy", "http://p:3128", "http://p:3128/"),
		("no_proxy", "localhost", "localhost,"),
	] {
		assert_eq!(other_spelling(name, OsStr::new(value)), spelled, "{name}");
		assert_eq!(
			plain_spelling(OsStr::new(name), OsStr::new(spelled)),
			value,
			"{name}"
		);
	}
	for (name, value) in [("HOME", "/home/me"), ("TERM", "dumb"), ("EMPTY", "")] {
		assert_eq!(plain_spelling(OsStr::new(name), OsStr::new(value)), value);
	}
}

#[test]
fn link_and_its_target_are_the_same_path() {
	let directory = TempDir::new().unwrap();
	let real = fs::canonicalize(directory.path()).unwrap().join("real");
	let link = directory.path().join("link");
	fs::create_dir_all(&real).unwrap();
	symlink(&real, &link).unwrap();
	assert_eq!(path_spelling_list(&link), [link, real.clone()]);
	assert_eq!(path_spelling_list(&real.join("")), [real]);
}

#[test]
fn file_system_root_is_never_replaced() {
	assert_eq!(path_spelling_list(Path::new("/")), Vec::<PathBuf>::new());
	assert_eq!(tidy_path(Path::new("/a//b/")), Path::new("/a/b"));
}
