use std::path::Path;

use setting::Check;

use crate::launcher::{Launcher, argument_list, program_word_list};

const ACTION_LIST: [&str; 8] = [
	"add",
	"develop",
	"install",
	"remove",
	"sync",
	"uninstall",
	"update",
	"upgrade",
];
const MANAGER_LIST: [&str; 6] = ["conda", "mamba", "micromamba", "pdm", "pipenv", "poetry"];
const OWN_PLACE_LIST: [&str; 8] = [
	"--dry-run",
	"--prefix",
	"--root",
	"--target",
	"-t",
	".venv",
	"venv",
	"virtualenv",
];
const PIP: &str = "pip";
const SETUP_FILE: &str = "setup.py";
const UV: &str = "uv";
const UV_MODE_LIST: [&str; 3] = [PIP, "run", "tool"];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Installation {
	Anywhere,
	#[default]
	Never,
	OnlyInEnvironment,
}

impl Installation {
	pub(crate) fn of(check: &Check, launcher: &Launcher) -> Self {
		let argument_list = argument_list(check);
		if launcher.is_apart() && !asks_uv_for_pip(argument_list) {
			return Self::Never;
		}
		let word_list: Vec<&str> = argument_list
			.iter()
			.flat_map(|argument| program_word_list(argument))
			.filter(|word| !word.is_empty())
			.collect();
		let names_a_place = word_list.iter().any(|word| OWN_PLACE_LIST.contains(word));
		let is_plain = runs_installer(&word_list, is_plain_installer);
		if is_plain && !names_a_place {
			Self::Anywhere
		} else if is_plain || runs_installer(&word_list, |name| MANAGER_LIST.contains(&name)) {
			Self::OnlyInEnvironment
		} else {
			Self::Never
		}
	}
}

fn asks_uv_for_pip(argument_list: &[String]) -> bool {
	let is_uv = argument_list
		.first()
		.is_some_and(|program| Path::new(program).ends_with(UV));
	is_uv
		&& argument_list
			.iter()
			.skip(1)
			.find(|argument| UV_MODE_LIST.contains(&argument.as_str()))
			.is_some_and(|mode| mode == PIP)
}

fn is_plain_installer(name: &str) -> bool {
	name == SETUP_FILE
		|| name.strip_prefix(PIP).is_some_and(|version| {
			version
				.bytes()
				.all(|byte| byte.is_ascii_digit() || byte == b'.')
		})
}

fn runs_installer(word_list: &[&str], is_installer: impl Fn(&str) -> bool) -> bool {
	let name_list: Vec<&str> = word_list
		.iter()
		.copied()
		.filter(|word| !word.starts_with('-'))
		.collect();
	name_list
		.array_windows()
		.any(|[program, action]| is_installer(program) && ACTION_LIST.contains(action))
}
