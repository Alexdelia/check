use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use crate::caller_env::caller_env;
use crate::store_path::STORE;
use crate::test_support::{ShellSandbox, environment};

const IDENTITY_LIST: [&str; 4] = ["HOME", "LOGNAME", "TERM", "USER"];

const PATH_LIST: [&str; 22] = [
	"NIX_CACHE_HOME",
	"NIX_CONFIG_HOME",
	"NIX_CONF_DIR",
	"NIX_DAEMON_SOCKET_PATH",
	"NIX_DATA_DIR",
	"NIX_DATA_HOME",
	"NIX_LOCALSTATE_DIR",
	"NIX_LOG_DIR",
	"NIX_SSL_CERT_FILE",
	"NIX_STATE_DIR",
	"NIX_STATE_HOME",
	"NIX_STORE_DIR",
	"NIX_USER_CONF_FILES",
	"PATH",
	"SSH_AUTH_SOCK",
	"SSL_CERT_FILE",
	"XDG_CACHE_HOME",
	"XDG_CONFIG_DIRS",
	"XDG_CONFIG_HOME",
	"XDG_DATA_HOME",
	"XDG_RUNTIME_DIR",
	"XDG_STATE_HOME",
];

const TEXT_LIST: [(&str, &str); 11] = [
	("ALL_PROXY", "value/"),
	("HTTPS_PROXY", "value/"),
	("NIX_CONFIG", "value\n"),
	("NIX_REMOTE", "value?"),
	("NIX_SSHOPTS", "value "),
	("NO_PROXY", "value,"),
	("all_proxy", "value/"),
	("ftp_proxy", "value/"),
	("http_proxy", "value/"),
	("https_proxy", "value/"),
	("no_proxy", "value,"),
];

#[test]
fn everything_nix_and_git_need_is_handed_over_and_nothing_else() {
	let caller = |name: &str| {
		let is_text = TEXT_LIST.iter().any(|(text, _)| *text == name);
		Some(OsString::from(if is_text { "value" } else { "/x" }))
	};
	let mut expected = environment(&TEXT_LIST);
	expected.extend(environment(&IDENTITY_LIST.map(|name| (name, "/x"))));
	expected.extend(environment(&PATH_LIST.map(|name| (name, "//x"))));
	assert_eq!(caller_env(&caller, Path::new(STORE)), expected);
	for left_out in [
		"IN_NIX_SHELL",
		"LANG",
		"NIX_BUILD_TOP",
		"NIX_CFLAGS_COMPILE",
		"NIX_PATH",
		"SECRET",
		"XDG_DATA_DIRS",
	] {
		assert!(!expected.contains_key(OsStr::new(left_out)), "{left_out}");
	}
}

#[test]
fn empty_setting_and_certificate_of_a_surrounding_shell_are_not_handed() {
	let caller = |name: &str| match name {
		"NIX_SSL_CERT_FILE" => Some(OsString::from("/no-cert-file.crt")),
		"SSL_CERT_FILE" => Some(OsString::new()),
		_ => None,
	};
	assert!(caller_env(&caller, Path::new(STORE)).is_empty());
}

#[test]
fn search_path_keeps_absolute_folders_outside_of_the_store() {
	let caller = |name: &str| {
		(name == "PATH").then(|| OsString::from("/nix/store/abc-typos/bin::/usr/bin:.:rel:/me/bin"))
	};
	assert_eq!(
		caller_env(&caller, Path::new(STORE)),
		environment(&[("PATH", "//usr/bin://me/bin")])
	);
}

#[test]
fn store_entry_that_holds_a_needed_program_is_kept() {
	let sandbox = ShellSandbox::new();
	let entry_list =
		["bash", "git", "nix", "typos"].map(|name| (name, sandbox.add_store_path(name)));
	for (name, entry) in &entry_list {
		fs::write(entry.join(name), "").unwrap();
	}
	let path_list = entry_list.map(|(_, entry)| entry.into_os_string());
	let caller = |name: &str| (name == "PATH").then(|| path_list.join(OsStr::new(":")));
	let env = caller_env(&caller, sandbox.store());
	let kept: Vec<PathBuf> = env[OsStr::new("PATH")]
		.to_str()
		.unwrap()
		.split(':')
		.map(PathBuf::from)
		.collect();
	assert_eq!(kept, path_list[..3]);
}
