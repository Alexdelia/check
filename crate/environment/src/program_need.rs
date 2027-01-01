use std::ffi::OsStr;
use std::path::Path;

use setting::{Check, Kind, ROOT_PLACEHOLDER, TestRule, ToolFormat};

const CARGO: &str = "cargo";
const COVERAGE_PROGRAM: &str = "cargo-llvm-cov";
const DART: &str = "dart";
const FLUTTER: &str = "flutter";
const NIX: &str = "nix";
const PLACE_SEPARATOR: char = '/';
const TEST_PROGRAM_LIST: [&str; 3] = [CARGO, "cargo-nextest", "rustc"];

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct ProgramNeed {
	pub name_list: Vec<String>,
	pub optional_name_list: Vec<String>,
}

impl ProgramNeed {
	fn new<'name>(needed_list: impl Iterator<Item = &'name str>) -> Self {
		let mut name_list: Vec<String> = Vec::new();
		for name in needed_list {
			if !is_project_file(name) && !name_list.iter().any(|known| known == name) {
				name_list.push(name.to_owned());
			}
		}
		Self {
			name_list,
			optional_name_list: Vec::new(),
		}
	}

	pub(crate) fn of(check: &Check) -> Option<Self> {
		match &check.kind {
			Kind::Command(command) => Some(Self {
				optional_name_list: command.optional_program_list.clone(),
				..Self::new(
					first(&command.argv).chain(command.program_list.iter().map(String::as_str)),
				)
			}),
			Kind::Format(format) => Some(Self::new(format_program_list(format))),
			Kind::Policy(_) => None,
			Kind::Test(rule) => Some(Self::new(test_program_list(rule))),
		}
	}

	fn uses(&self, tool: &str) -> bool {
		self.name_list
			.iter()
			.filter_map(|name| Path::new(name).file_name().and_then(OsStr::to_str))
			.filter_map(|name| name.strip_prefix(tool))
			.any(|rest| rest.is_empty() || rest.starts_with('-'))
	}

	pub(crate) fn uses_cargo(&self) -> bool {
		self.uses(CARGO)
	}

	pub(crate) fn uses_flutter(&self) -> bool {
		self.uses(DART) || self.uses(FLUTTER)
	}

	pub(crate) fn uses_nix(&self) -> bool {
		self.uses(NIX)
	}
}

fn first(argv: &[String]) -> impl Iterator<Item = &str> {
	argv.first().map(String::as_str).into_iter()
}

fn format_program_list(format: &ToolFormat) -> impl Iterator<Item = &str> {
	first(&format.argv)
		.chain(
			format
				.argv_group_list
				.iter()
				.flat_map(|group| first(&group.argv)),
		)
		.chain(format.list_argv.iter().flat_map(|argv| first(argv)))
		.chain(format.program_list.iter().map(String::as_str))
}

fn is_project_file(name: &str) -> bool {
	name.starts_with(ROOT_PLACEHOLDER)
		|| (name.contains(PLACE_SEPARATOR) && !name.starts_with(PLACE_SEPARATOR))
}

#[must_use]
pub fn needed_program_list(check: &Check) -> Vec<String> {
	ProgramNeed::of(check).map_or_default(|need| need.name_list)
}

fn test_program_list(rule: &TestRule) -> impl Iterator<Item = &str> {
	TEST_PROGRAM_LIST
		.into_iter()
		.chain(rule.coverage.is_some().then_some(COVERAGE_PROGRAM))
		.chain(rule.program_list.iter().map(String::as_str))
}
