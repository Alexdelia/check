use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use setting::Check;

use crate::caller_base::CallerBase;
use crate::launcher::Launcher;
use crate::name_pattern::{is_exact, matches};
use crate::program_need::ProgramNeed;
use crate::variable_name::{CERTIFICATE_LIST, HOME, USER_FOLDER_LIST, is_barred};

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
const FIXED_LIST: [(&str, &str); 7] = [
	("CARGO_TERM_COLOR", "never"),
	("CHECK", "1"),
	("CHECK_HOOK", "1"),
	("GIT_OPTIONAL_LOCKS", "0"),
	("LANG", "C.UTF-8"),
	("NO_COLOR", "1"),
	("TERM", "dumb"),
];
const IDENTITY_LIST: [&str; 2] = ["LOGNAME", "USER"];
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
const USER_GIT_LIST: [&str; 3] = [
	"GIT_CONFIG_GLOBAL",
	"GIT_CONFIG_NOSYSTEM",
	"GIT_CONFIG_SYSTEM",
];

#[derive(Clone, Copy)]
pub(crate) struct CallerLayer<'layer> {
	pub base: &'layer CallerBase,
	pub check: &'layer Check,
	pub has_shell: bool,
	pub launcher: &'layer Launcher,
	pub need: &'layer ProgramNeed,
}

impl CallerLayer<'_> {
	pub(crate) fn base_map(&self) -> BTreeMap<OsString, OsString> {
		let git_list = if self.own_home().is_some() {
			[].as_slice()
		} else {
			NO_USER_GIT_LIST.as_slice()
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
			.chain(self.given(network_list))
			.collect()
	}

	fn chooses_home(&self) -> bool {
		self.check.env_map.contains_key(HOME)
	}

	fn given(&self, name_list: &[&str]) -> Vec<(OsString, OsString)> {
		name_list
			.iter()
			.filter_map(|name| {
				let value = self
					.base
					.caller
					.variable(name)
					.filter(|value| *value != ABSENT_CERTIFICATE)?;
				Some((OsString::from(name), value.to_owned()))
			})
			.collect()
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
			.base
			.caller
			.variable_map
			.iter()
			.filter(|(name, _)| *name != HOME && !is_barred(name) && self.passes(name))
			.map(|(name, value)| (name.clone(), value.clone()));
		self.given(compiler_list)
			.into_iter()
			.chain(self.given(nix_list))
			.chain(asked)
			.collect()
	}

	pub(crate) fn own_home(&self) -> Option<&Path> {
		self.base.home.as_deref().filter(|_| !self.chooses_home())
	}

	fn passes(&self, name: &OsStr) -> bool {
		self.check
			.pass_env_list
			.iter()
			.any(|pattern| matches(pattern, name))
	}

	pub(crate) fn unset_list(&self) -> Vec<&str> {
		self.check
			.pass_env_list
			.iter()
			.map(String::as_str)
			.filter(|name| {
				is_exact(name)
					&& *name != HOME
					&& !is_barred(OsStr::new(name))
					&& self.base.caller.variable(name).is_none()
			})
			.collect()
	}

	pub(crate) fn user_map(&self) -> BTreeMap<OsString, OsString> {
		let user_folder_list = if self.chooses_home() {
			&[]
		} else {
			USER_FOLDER_LIST.as_slice()
		};
		let home = self.own_home();
		let git_list = if home.is_some() {
			USER_GIT_LIST.as_slice()
		} else {
			&[]
		};
		self.base
			.tool_folder_map
			.clone()
			.into_iter()
			.chain(self.launcher.given_map(&self.base.caller))
			.chain(self.given(&IDENTITY_LIST))
			.chain(self.given(&CERTIFICATE_LIST))
			.chain(self.given(user_folder_list))
			.chain(self.given(git_list))
			.chain(home.map(|folder| (HOME.into(), folder.into())))
			.collect()
	}
}
