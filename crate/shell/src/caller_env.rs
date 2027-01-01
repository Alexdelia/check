use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::search_path::{entry_list, finds_program};
use crate::spelling::other_spelling;

pub(crate) const NO_CERTIFICATE: &str = "/no-cert-file.crt";
pub(crate) const SEARCH_PATH: &str = "PATH";

const IDENTITY_LIST: [&str; 4] = ["HOME", "LOGNAME", "TERM", "USER"];
const NEEDED_PROGRAM_LIST: [&str; 2] = ["nix", "git"];

const SETTING_LIST: [&str; 32] = [
	"ALL_PROXY",
	"HTTPS_PROXY",
	"NIX_CACHE_HOME",
	"NIX_CONFIG",
	"NIX_CONFIG_HOME",
	"NIX_CONF_DIR",
	"NIX_DAEMON_SOCKET_PATH",
	"NIX_DATA_DIR",
	"NIX_DATA_HOME",
	"NIX_LOCALSTATE_DIR",
	"NIX_LOG_DIR",
	"NIX_REMOTE",
	"NIX_SSHOPTS",
	"NIX_SSL_CERT_FILE",
	"NIX_STATE_DIR",
	"NIX_STATE_HOME",
	"NIX_STORE_DIR",
	"NIX_USER_CONF_FILES",
	"NO_PROXY",
	"SSH_AUTH_SOCK",
	"SSL_CERT_FILE",
	"XDG_CACHE_HOME",
	"XDG_CONFIG_DIRS",
	"XDG_CONFIG_HOME",
	"XDG_DATA_HOME",
	"XDG_RUNTIME_DIR",
	"XDG_STATE_HOME",
	"all_proxy",
	"ftp_proxy",
	"http_proxy",
	"https_proxy",
	"no_proxy",
];

pub(crate) fn caller_env(
	caller: &dyn Fn(&str) -> Option<OsString>,
	store: &Path,
) -> BTreeMap<OsString, OsString> {
	let search_path = caller(SEARCH_PATH).map(|path| {
		(
			OsString::from(SEARCH_PATH),
			handed_search_path(&path, store),
		)
	});
	setting_list(caller).chain(search_path).collect()
}

pub(crate) fn command_env(
	caller: &dyn Fn(&str) -> Option<OsString>,
) -> BTreeMap<OsString, OsString> {
	let search_path = caller(SEARCH_PATH).map(|path| {
		(
			OsString::from(SEARCH_PATH),
			other_folder_list(entry_list(&path).into_iter()),
		)
	});
	setting_list(caller).chain(search_path).collect()
}

fn setting_list(
	caller: &dyn Fn(&str) -> Option<OsString>,
) -> impl Iterator<Item = (OsString, OsString)> {
	let identity = IDENTITY_LIST
		.iter()
		.filter_map(|name| Some((OsString::from(name), caller(name)?)));
	let setting = SETTING_LIST.iter().filter_map(|name| {
		let value = caller(name).filter(|value| !value.is_empty() && value != NO_CERTIFICATE)?;
		Some((OsString::from(name), other_spelling(name, &value)))
	});
	identity.chain(setting)
}

fn handed_search_path(search_path: &OsStr, store: &Path) -> OsString {
	other_folder_list(
		entry_list(search_path)
			.into_iter()
			.filter(|entry| !Path::new(entry).starts_with(store) || holds_needed_program(entry)),
	)
}

fn holds_needed_program(entry: &OsStr) -> bool {
	NEEDED_PROGRAM_LIST
		.iter()
		.any(|program| finds_program(entry, program))
}

#[must_use]
pub fn has_nix(caller: &dyn Fn(&str) -> Option<OsString>) -> bool {
	caller(SEARCH_PATH).is_some_and(|path| finds_program(&path, "nix"))
}

fn other_folder_list<'path>(folder_list: impl Iterator<Item = &'path OsStr>) -> OsString {
	folder_list
		.filter(|entry| Path::new(entry).is_absolute())
		.map(|entry| other_spelling(SEARCH_PATH, entry))
		.collect::<Vec<_>>()
		.join(OsStr::new(":"))
}

pub(crate) fn missing_program(search_path: &OsStr) -> Option<&'static str> {
	NEEDED_PROGRAM_LIST
		.into_iter()
		.find(|program| !finds_program(search_path, program))
}
