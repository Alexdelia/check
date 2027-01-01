use std::ffi::OsStr;

use crate::handed_path::HandedPath;
use crate::test_support::environment;

#[test]
fn second_slash_given_to_a_handed_path_is_taken_back() {
	let handed = environment(&[
		("HOME", "/home/me"),
		("NIX_CONFIG", "cores = 1\n"),
		("PATH", "//bin://usr/bin"),
		("XDG_CACHE_HOME", "//home/me/.cache"),
		("https_proxy", "http://p:3128/"),
		("no_proxy", "own,"),
	]);
	let handed_path = HandedPath::of(&handed, &[("no_proxy".into(), "own,".into())]);
	for (value, expected) in [
		("//home/me/.cache/x", "/home/me/.cache/x"),
		("--cache //home/me/.cache", "--cache /home/me/.cache"),
		("-I//home/me/.cache/a -b", "-I/home/me/.cache/a -b"),
		("//bin/git", "/bin/git"),
		("//home/me/.cached", "//home/me/.cached"),
		("//home/me", "//home/me"),
		("http://bin/x", "http://bin/x"),
		("file:///home/me/.cache", "file:///home/me/.cache"),
		("a//bin", "a//bin"),
		("/bin", "/bin"),
		("cores = 1\n", "cores = 1"),
		("http://p:3128/", "http://p:3128"),
		("own,", "own,"),
		("", ""),
	] {
		assert_eq!(handed_path.restored(OsStr::new(value)), expected, "{value}");
	}
}
