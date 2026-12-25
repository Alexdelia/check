use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use setting::Check;

use crate::Caller;
use crate::name_pattern::{is_exact, matches};
use crate::program_need::ProgramNeed;
use crate::variable_name::{HOME, is_barred};

const ABSENT_CERTIFICATE: &str = "/no-cert-file.crt";
const COMPILER_LIST: [&str; 11] = [
	"CARGO_ENCODED_RUSTFLAGS",
	"CC",
	"CPATH",
	"CXX",
	"LD_LIBRARY_PATH",
	"LIBRARY_PATH",
	"NIX_CFLAGS_COMPILE",
	"NIX_LDFLAGS",
	"PKG_CONFIG_PATH",
	"RUSTFLAGS",
	"RUSTUP_TOOLCHAIN",
];
const FIXED_LIST: [(&str, &str); 6] = [
	("CARGO_TERM_COLOR", "never"),
	("CHECK", "1"),
	("CHECK_HOOK", "1"),
	("LANG", "C.UTF-8"),
	("NO_COLOR", "1"),
	("TERM", "dumb"),
];
const HOME_FOLDER_LIST: [&str; 4] = [
	"XDG_CACHE_HOME",
	"XDG_CONFIG_HOME",
	"XDG_DATA_HOME",
	"XDG_STATE_HOME",
];
const IDENTITY_LIST: [&str; 4] = ["LOGNAME", "NIX_SSL_CERT_FILE", "SSL_CERT_FILE", "USER"];
const NETWORK_LIST: [&str; 9] = [
	"ALL_PROXY",
	"HTTPS_PROXY",
	"HTTP_PROXY",
	"NO_PROXY",
	"SSH_AUTH_SOCK",
	"all_proxy",
	"http_proxy",
	"https_proxy",
	"no_proxy",
];
const NIX_LIST: [&str; 4] = [
	"NIX_CONFIG",
	"NIX_PATH",
	"NIX_REMOTE",
	"NIX_USER_CONF_FILES",
];
const NO_USER_GIT_LIST: [(&str, &str); 2] = [
	("GIT_CONFIG_GLOBAL", "/dev/null"),
	("GIT_CONFIG_NOSYSTEM", "1"),
];
const TOOLCHAIN_FOLDER_LIST: [(&str, &str); 2] =
	[("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")];

#[derive(Clone, Copy)]
pub(crate) struct CallerLayer<'layer> {
	pub caller: &'layer Caller,
	pub check: &'layer Check,
	pub has_shell: bool,
	pub need: &'layer ProgramNeed,
}

impl CallerLayer<'_> {
	pub(crate) fn base_map(&self) -> BTreeMap<OsString, OsString> {
		let own_home = self.own_home();
		let git_list = if own_home.is_some() {
			[].as_slice()
		} else {
			NO_USER_GIT_LIST.as_slice()
		};
		let home_folder_list = if own_home.is_some() {
			HOME_FOLDER_LIST.as_slice()
		} else {
			&[]
		};
		let network_list = if self.check.network || self.need.uses_nix() {
			NETWORK_LIST.as_slice()
		} else {
			&[]
		};
		FIXED_LIST
			.iter()
			.chain(git_list)
			.map(|&(name, value)| (name.into(), value.into()))
			.chain(self.given(&IDENTITY_LIST))
			.chain(self.given(home_folder_list))
			.chain(self.given(network_list))
			.chain(self.toolchain_folder_list())
			.chain(own_home.map(|home| (HOME.into(), home.to_owned())))
			.collect()
	}

	fn given(&self, name_list: &[&str]) -> Vec<(OsString, OsString)> {
		name_list
			.iter()
			.filter_map(|name| {
				let value = self
					.caller
					.variable(name)
					.filter(|value| *value != ABSENT_CERTIFICATE)?;
				Some((OsString::from(name), value.to_owned()))
			})
			.collect()
	}

	fn home(&self) -> Option<&OsStr> {
		self.caller.variable(HOME).filter(|home| !home.is_empty())
	}

	pub(crate) fn keyed_map(&self) -> BTreeMap<OsString, OsString> {
		let compiler_list = if self.has_shell {
			&[]
		} else {
			COMPILER_LIST.as_slice()
		};
		let nix_list = if self.need.uses_nix() {
			NIX_LIST.as_slice()
		} else {
			&[]
		};
		let asked = self
			.caller
			.variable_map
			.iter()
			.filter(|(name, _)| !is_barred(name) && self.passes(name))
			.map(|(name, value)| (name.clone(), value.clone()));
		self.given(compiler_list)
			.into_iter()
			.chain(self.given(nix_list))
			.chain(asked)
			.collect()
	}

	pub(crate) fn own_home(&self) -> Option<&OsStr> {
		let is_wanted = self.check.network || self.need.uses_nix() || self.passes(OsStr::new(HOME));
		self.home()
			.filter(|_| is_wanted && !self.check.env_map.contains_key(HOME))
	}

	fn passes(&self, name: &OsStr) -> bool {
		self.check
			.pass_env_list
			.iter()
			.any(|pattern| matches(pattern, name))
	}

	fn toolchain_folder_list(&self) -> Vec<(OsString, OsString)> {
		TOOLCHAIN_FOLDER_LIST
			.iter()
			.filter_map(|&(name, below_home)| {
				let folder = self
					.caller
					.variable(name)
					.filter(|folder| !folder.is_empty())
					.map(PathBuf::from)
					.or_else(|| Some(PathBuf::from(self.home()?).join(below_home)))?;
				Some((
					name.into(),
					self.caller.directory.join(folder).into_os_string(),
				))
			})
			.collect()
	}

	pub(crate) fn unset_list(&self) -> Vec<&str> {
		self.check
			.pass_env_list
			.iter()
			.map(String::as_str)
			.filter(|name| {
				is_exact(name)
					&& !is_barred(OsStr::new(name))
					&& self.caller.variable(name).is_none()
			})
			.collect()
	}
}
