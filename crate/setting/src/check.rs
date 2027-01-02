use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::definition::{definition_text, rule_text};
use crate::work_folder::nearest_of;
use crate::{ConfigName, DirectoryRule, FileRule, Kind, LeftOut, PartialExclude, Stage};

#[derive(Clone, Debug)]
pub struct Check {
	pub after_list: Vec<String>,
	pub cache: CacheRule,
	pub counted: Option<FileRule>,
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
	pub left_out: LeftOut,
	pub name: String,
	pub network: bool,
	pub own_exclude: PartialExclude,
	pub pass_env_list: Vec<String>,
	pub preset: Option<String>,
	pub promise: Promise,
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
	pub takes_no_folder: bool,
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Promise {
	#[default]
	Absent,
	Given,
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
	pub const fn is_by_folder(&self) -> bool {
		matches!(self.unit, UnitRule::Directory(_))
	}

	#[must_use]
	pub fn judged_definition(&self) -> String {
		if self.is_by_folder() && !self.kind.is_given_file() {
			self.file_definition()
		} else {
			self.definition()
		}
	}

	#[must_use]
	pub fn own_folder_of(&self, file: &Path) -> Option<&Path> {
		nearest_of(&self.folder_set, file)
	}
}
