use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use setting::{Check, Kind};

use crate::content_text::{ABSENT, content_text};
use crate::home_config::{cargo_part, home_part_map};
use crate::home_file_list::HOME_FILE_LIST;
use crate::nix_config::nix_part;
use crate::program_need::ProgramNeed;

const CARGO_CONFIG_PART: &str = "cargo home config.toml";
const GIT_CONFIG_LIST: [&str; 2] = ["$XDG_CONFIG_HOME/git/config", ".gitconfig"];
const GIT_CONFIG_VARIABLE: &str = "GIT_CONFIG_GLOBAL";
const GIT_SYSTEM_FILE: &str = "/etc/gitconfig";
const GIT_SYSTEM_PART: &str = "git system config";
const GIT_SYSTEM_VARIABLE: &str = "GIT_CONFIG_SYSTEM";
const GIT_WITHOUT_SYSTEM_VARIABLE: &str = "GIT_CONFIG_NOSYSTEM";
const NIX_CONFIG_PART: &str = "nix config";
const NO_LIST: [&str; 5] = ["", "0", "false", "no", "off"];

#[derive(Clone, Copy)]
pub(crate) struct ConfigPart<'part> {
	pub check: &'part Check,
	pub need: &'part ProgramNeed,
	pub reads_freely: bool,
	pub variable_map: &'part BTreeMap<OsString, OsString>,
}

impl ConfigPart<'_> {
	fn asks_git(&self) -> bool {
		self.reads_freely || self.check.network || self.need.uses_nix()
	}

	fn free_map(&self) -> BTreeMap<String, String> {
		let entry_list = HOME_FILE_LIST.iter().copied();
		home_part_map(entry_list, self.variable_map)
			.into_iter()
			.filter(|(_, text)| text != ABSENT)
			.collect()
	}

	fn git_system_file(&self) -> Option<PathBuf> {
		let is_left_out = self
			.variable_map
			.get(OsStr::new(GIT_WITHOUT_SYSTEM_VARIABLE))
			.is_some_and(|value| !NO_LIST.iter().any(|no| value.eq_ignore_ascii_case(no)));
		(!is_left_out).then(|| {
			self.variable_map
				.get(OsStr::new(GIT_SYSTEM_VARIABLE))
				.map_or_else(|| PathBuf::from(GIT_SYSTEM_FILE), PathBuf::from)
		})
	}

	fn home_config_list(&self) -> &[String] {
		match &self.check.kind {
			Kind::Command(command) => &command.home_config_list,
			Kind::Format(format) => &format.home_config_list,
			Kind::Policy(_) | Kind::Test(_) => &[],
		}
	}

	pub(crate) fn map(&self) -> BTreeMap<String, String> {
		let mut part_map = if self.reads_freely {
			self.free_map()
		} else {
			BTreeMap::new()
		};
		let entry_list = self.home_config_list().iter().map(String::as_str);
		part_map.extend(home_part_map(entry_list, self.variable_map));
		if self.asks_git() {
			part_map.extend(home_part_map(
				GIT_CONFIG_LIST.iter().copied(),
				self.variable_map,
			));
			if let Some(file) = self.git_system_file() {
				drop(part_map.insert(GIT_SYSTEM_PART.to_owned(), content_text(&file)));
			}
			if let Some(file) = self.variable_map.get(OsStr::new(GIT_CONFIG_VARIABLE)) {
				drop(part_map.insert(
					format!("home {GIT_CONFIG_VARIABLE}"),
					content_text(Path::new(file)),
				));
			}
		}
		if self.need.uses_cargo() || self.reads_freely {
			drop(part_map.insert(CARGO_CONFIG_PART.to_owned(), cargo_part(self.variable_map)));
		}
		if self.need.uses_nix() || self.reads_freely {
			drop(part_map.insert(NIX_CONFIG_PART.to_owned(), nix_part(self.variable_map)));
		}
		part_map
	}
}
