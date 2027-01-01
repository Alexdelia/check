use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use setting::{Check, Kind};

use crate::Caller;

const APART_LIST: [&str; 2] = ["uv", "uvx"];
pub(crate) const JOINING_LIST: [&str; 3] = ["pdm", "pipenv", "poetry"];
const LAUNCHER_LIST: [(&str, &str); 8] = [
	("hatch", "HATCH_"),
	("nox", "NOX_"),
	("pdm", "PDM_"),
	("pipenv", "PIPENV_"),
	("poetry", "POETRY_"),
	("tox", "TOX_"),
	("uv", "UV_"),
	("uvx", "UV_"),
];
const OWNING_LIST: [&str; 3] = ["hatch", "nox", "tox"];
const RUNNING_LIST: [&str; 7] = [
	"HATCH_ENV_ACTIVE",
	"PIPENV_ACTIVE",
	"POETRY_ACTIVE",
	"TOX_ENV_DIR",
	"TOX_ENV_NAME",
	"TOX_WORK_DIR",
	"UV_RUN_RECURSION_DEPTH",
];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Launcher {
	is_apart: bool,
	name_set: BTreeSet<&'static str>,
}

impl Launcher {
	pub(crate) fn given_map(&self, caller: &Caller) -> BTreeMap<OsString, OsString> {
		caller
			.variable_map
			.iter()
			.filter(|(name, _)| self.reads(name))
			.map(|(name, value)| (name.clone(), value.clone()))
			.collect()
	}

	pub(crate) const fn is_apart(&self) -> bool {
		self.is_apart
	}

	pub(crate) fn joins_the_active(&self) -> bool {
		JOINING_LIST.iter().any(|name| self.starts(name))
	}

	pub(crate) fn of(check: &Check) -> Self {
		let argument_list = argument_list(check);
		let word_set: BTreeSet<&str> = argument_list
			.iter()
			.flat_map(|argument| program_word_list(argument))
			.collect();
		Self {
			is_apart: argument_list
				.first()
				.and_then(|program| Path::new(program).file_name())
				.is_some_and(|program| APART_LIST.iter().any(|name| program == *name)),
			name_set: LAUNCHER_LIST
				.iter()
				.map(|(name, _)| *name)
				.filter(|name| word_set.contains(name))
				.collect(),
		}
	}

	pub(crate) fn outside(&self, has_environment: bool) -> Option<&'static str> {
		let joining_list = if has_environment {
			[].as_slice()
		} else {
			JOINING_LIST.as_slice()
		};
		OWNING_LIST
			.iter()
			.chain(joining_list)
			.copied()
			.find(|name| self.starts(name))
	}

	pub(crate) fn reads(&self, variable: &OsStr) -> bool {
		!RUNNING_LIST.iter().any(|known| variable == *known)
			&& LAUNCHER_LIST.iter().any(|(name, start)| {
				self.starts(name) && variable.as_bytes().starts_with(start.as_bytes())
			})
	}

	pub(crate) fn starts(&self, name: &str) -> bool {
		self.name_set.contains(name)
	}
}

pub(crate) fn argument_list(check: &Check) -> &[String] {
	match &check.kind {
		Kind::Command(command) => &command.argv,
		Kind::Format(format) => &format.argv,
		Kind::Policy(_) | Kind::Test(_) => &[],
	}
}

pub(crate) fn program_word_list(argument: &str) -> impl Iterator<Item = &str> {
	argument.split(|letter: char| !letter.is_alphanumeric() && !matches!(letter, '-' | '.' | '_'))
}
