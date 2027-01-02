use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::definition::{definition_text, rule_text};
use crate::work_folder::nearest_of;
use crate::{ConfigName, DirectoryRule, FileRule, Kind, PartialExclude, Stage};

const BUILD_PRESET_LIST: [&str; 3] = ["clippy", "doctest", "rustdoc"];

#[derive(Clone, Debug)]
pub struct Check {
	pub after_list: Vec<String>,
	pub cache: CacheRule,
	pub description: Option<String>,
	pub directory: PathBuf,
	pub env_map: BTreeMap<String, String>,
	pub exclude_list: Vec<PartialExclude>,
	pub file: FileRule,
	pub folder_set: BTreeSet<PathBuf>,
	pub glob_list: Vec<OwnGlob>,
	pub hint: Option<String>,
	pub input: Option<FileRule>,
	pub is_slot_fixed: bool,
	pub kind: Kind,
	pub lane: Option<String>,
	pub name: String,
	pub network: bool,
	pub own_exclude: PartialExclude,
	pub pass_env_list: Vec<String>,
	pub preset: Option<String>,
	pub recorded: bool,
	pub slot: Option<u32>,
	pub stage: Stage,
	pub start: DirectoryRule,
	pub timeout: Option<Duration>,
	pub unit: UnitRule,
}

#[derive(Clone, Debug)]
pub struct OwnGlob {
	pub key: &'static str,
	pub pattern: String,
	pub place: String,
	pub rule: FileRule,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnitFolder {
	pub marker_list: Vec<ConfigName>,
	pub rule: DirectoryRule,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CacheRule {
	#[default]
	Content,
	For(Duration),
	Never,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum UnitRule {
	Directory(UnitFolder),
	#[default]
	File,
	Project,
}

impl Check {
	#[must_use]
	pub fn definition(&self) -> String {
		definition_text(self, Some(rule_text(&self.file)))
	}

	#[must_use]
	pub fn file_definition(&self) -> String {
		definition_text(self, None)
	}

	#[must_use]
	pub fn folder_of(&self, file: &Path) -> &Path {
		self.own_folder_of(file).unwrap_or(&self.directory)
	}

	#[must_use]
	pub fn is_cargo_build(&self) -> bool {
		matches!(self.kind, Kind::Command(_))
			&& self
				.preset
				.as_deref()
				.is_some_and(|preset| BUILD_PRESET_LIST.contains(&preset))
	}

	#[must_use]
	pub fn own_folder_of(&self, file: &Path) -> Option<&Path> {
		nearest_of(&self.folder_set, file)
	}
}
