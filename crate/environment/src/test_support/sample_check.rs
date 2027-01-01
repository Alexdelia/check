use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use setting::{
	CacheRule, Check, DirectoryRule, FileRule, Kind, PartialExclude, Stage, ToolCommand, UnitRule,
};

pub(crate) fn command(argv: &[&str]) -> Check {
	of_kind(Kind::Command(ToolCommand {
		argv: argv.iter().map(|argument| (*argument).to_owned()).collect(),
		..ToolCommand::default()
	}))
}

pub(crate) fn of_kind(kind: Kind) -> Check {
	Check {
		after_list: Vec::new(),
		cache: CacheRule::Content,
		description: None,
		directory: PathBuf::new(),
		env_map: BTreeMap::new(),
		exclude_list: Vec::new(),
		file: FileRule::default(),
		folder_set: BTreeSet::new(),
		glob_list: Vec::new(),
		hint: None,
		input: None,
		is_slot_fixed: false,
		kind,
		lane: None,
		name: "sample".to_owned(),
		network: false,
		own_exclude: PartialExclude::default(),
		pass_env_list: Vec::new(),
		preset: None,
		recorded: false,
		slot: None,
		stage: Stage::Push,
		start: DirectoryRule::Root,
		timeout: None,
		unit: UnitRule::Project,
	}
}

pub(crate) fn preset_command(argv: &[&str]) -> Check {
	Check {
		preset: Some("sample".to_owned()),
		..command(argv)
	}
}
