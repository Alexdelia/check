use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::test_support::environment;
use crate::{ShellEnv, inherited_env};

const LOGIN_LIST: [&str; 13] = [
	"HOME", "USER", "LOGNAME", "PWD", "OLDPWD", "SHLVL", "SHELL", "TERM", "TMPDIR", "TMP", "TEMP",
	"TEMPDIR", "_",
];

#[test]
fn search_path_is_split_and_noise_is_left_out() {
	let mut variable_map = environment(&[
		("CC", "gcc"),
		("DX_DIR", "/r/dx"),
		("NIX_CFLAGS_COMPILE", " -frandom-seed=9570phqw0r -O1"),
		("NIX_ENFORCE_PURITY", "0"),
		("NIX_LDFLAGS", "-rpath /r/outputs/out/lib "),
		("NIX_SSL_CERT_FILE", "/no-cert-file.crt"),
		("PATH", "/s/gcc/bin:/usr/bin"),
		("XDG_DATA_DIRS", "/s/share"),
		("buildInputs", "/s/gcc"),
		("out", "/r/outputs/out"),
		("outputs", "out"),
	]);
	variable_map.extend(environment(&LOGIN_LIST.map(|name| (name, "login"))));
	assert_eq!(
		inherited_env(&variable_map),
		ShellEnv {
			path_list: ["/s/gcc/bin", "/usr/bin"].map(PathBuf::from).to_vec(),
			variable_map: environment(&[
				("CC", "gcc"),
				("DX_DIR", "/r/dx"),
				("NIX_CFLAGS_COMPILE", " -O1"),
			]),
			..ShellEnv::default()
		}
	);
}

#[test]
fn process_without_any_variable_has_an_empty_environment() {
	assert_eq!(inherited_env(&BTreeMap::new()), ShellEnv::default());
}

#[test]
fn a_variable_of_check_itself_is_no_part_of_the_environment() {
	let variable_map = environment(&[
		("CHECKER", "x"),
		("CHECK_PINNED", "1"),
		("CHECK_SHELL_CONFIG", "/s/check.toml"),
		("CHECK_SKIP", "typos"),
	]);
	assert_eq!(
		inherited_env(&variable_map),
		ShellEnv {
			config: Some(PathBuf::from("/s/check.toml")),
			variable_map: environment(&[("CHECKER", "x")]),
			..ShellEnv::default()
		}
	);
}
