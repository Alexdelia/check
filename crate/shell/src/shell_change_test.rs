use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::ShellEnv;
use crate::shell_change::shell_change;
use crate::test_support::environment;

fn changed(shell: &BTreeMap<OsString, OsString>) -> ShellEnv {
	let handed = environment(&[
		("PATH", "//bin"),
		("XDG_CACHE_HOME", "//home/me/.cache"),
		("XDG_CONFIG_HOME", "//home/me/.config"),
	]);
	shell_change(shell, &handed, &[])
}

#[test]
fn only_what_the_shell_set_is_kept_even_when_the_caller_has_the_same() {
	let change = changed(&environment(&[
		("CC", "gcc"),
		("PATH", "/s/gcc/bin://home/me/.cache/bin://bin"),
		("TOOL_CACHE", "//home/me/.cache/tool"),
		("XDG_CACHE_HOME", "//home/me/.cache"),
		("XDG_CONFIG_HOME", "/home/me/.config"),
	]));
	assert_eq!(
		change.path_list,
		["/s/gcc/bin", "/home/me/.cache/bin"].map(PathBuf::from)
	);
	assert_eq!(
		change.variable_map,
		environment(&[
			("CC", "gcc"),
			("TOOL_CACHE", "/home/me/.cache/tool"),
			("XDG_CONFIG_HOME", "/home/me/.config"),
		])
	);
}

#[test]
fn builder_noise_and_outputs_are_dropped() {
	let change = changed(&environment(&[
		("HOME", "/homeless-shelter"),
		("NIX_SSL_CERT_FILE", "/no-cert-file.crt"),
		("dev", "/r/outputs/dev"),
		("lib", "kept"),
		("outputs", "out dev"),
		("stdenv", "/nix/store/abc-stdenv"),
	]));
	assert_eq!(change.variable_map, environment(&[("lib", "kept")]));
}

#[test]
fn package_more_changes_only_the_search_path() {
	let one = changed(&environment(&[
		("CC", "gcc"),
		("NIX_CFLAGS_COMPILE", " -frandom-seed=9570phqw0r"),
		(
			"NIX_CFLAGS_COMPILE_FOR_BUILD",
			" -frandom-seed=9570phqw0r -O1",
		),
		("PATH", "/s/typos/bin://bin"),
		("XDG_DATA_DIRS", "/s/typos/share"),
	]));
	let two = changed(&environment(&[
		("CC", "gcc"),
		("NIX_CFLAGS_COMPILE", " -frandom-seed=akil5dbkby"),
		(
			"NIX_CFLAGS_COMPILE_FOR_BUILD",
			" -frandom-seed=akil5dbkby -O1",
		),
		("PATH", "/s/typos/bin:/s/hello/bin://bin"),
		("XDG_DATA_DIRS", "/s/typos/share:/s/hello/share"),
	]));
	assert_eq!(one.variable_map, two.variable_map);
	assert_eq!(
		one.variable_map,
		environment(&[("CC", "gcc"), ("NIX_CFLAGS_COMPILE_FOR_BUILD", " -O1")])
	);
	assert_eq!(
		two.path_list,
		["/s/typos/bin", "/s/hello/bin"].map(PathBuf::from)
	);
}

#[test]
fn library_folder_of_the_outputs_is_no_linker_flag() {
	let change = changed(&environment(&[
		("NIX_LDFLAGS", "-rpath /r one/outputs/out/lib  -L/s/lib"),
		("NIX_LDFLAGS_FOR_BUILD", "-rpath /r one/outputs/out/lib "),
		("OTHER", "-rpath /r one/outputs/out/lib"),
		("out", "/r one/outputs/out"),
		("outputs", "out"),
	]));
	assert_eq!(
		change.variable_map,
		environment(&[
			("NIX_LDFLAGS", "  -L/s/lib"),
			("OTHER", "-rpath /r one/outputs/out/lib"),
		])
	);
}

#[test]
fn shell_without_a_path_adds_no_entry() {
	assert_eq!(changed(&BTreeMap::new()), ShellEnv::default());
}
