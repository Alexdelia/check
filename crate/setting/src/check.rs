use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use crate::{FileRule, Kind, LeftOut, PartialExclude, Stage};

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
	pub glob_list: Vec<OwnGlob>,
	pub hint: Option<String>,
	pub input: Option<FileRule>,
	pub is_slot_fixed: bool,
	pub kind: Kind,
	pub lane: Option<String>,
	pub left_out: LeftOut,
	pub name: String,
	pub network: bool,
	pub pass_env_list: Vec<String>,
	pub preset: Option<String>,
	pub promise: Promise,
	pub recorded: bool,
	pub slot: Option<u32>,
	pub stage: Stage,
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
	Directory {
		marker: String,
	},
	#[default]
	File,
	Project,
}
