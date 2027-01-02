use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::iter::{once, once_with};
use std::path::{Path, PathBuf};

use setting::{Check, Kind, VARIANT_PLACEHOLDER};

use crate::argument_file::with_argument_file;
use crate::check_survey::CheckSurvey;
use crate::named_file::under_root;
use crate::remembered_choice::{
	ADDED_OPTION_VARIABLE, CONFIG_LIST, option_list, remembered_choice,
};
use crate::repo_path::inside;

const CONFIG_LETTER: char = 'c';
const CONFIG_OPTION: &str = "--config-file";
const OPTION_START: char = '-';
const TEST_SEPARATOR: &str = "::";
const TOP: &str = "/";

pub(crate) struct StartedCall<'plan> {
	survey: &'plan CheckSurvey<'plan>,
	variable_map: BTreeMap<String, String>,
	word_list: Vec<String>,
}

impl<'plan> StartedCall<'plan> {
	fn argument_file(&self, name: &str) -> Option<String> {
		self.config(&self.path_at(&self.survey.check.directory, name)?)
	}

	fn argument_list(&self) -> Vec<String> {
		self.word_list
			.iter()
			.chain(self.variable_map.get(ADDED_OPTION_VARIABLE))
			.flat_map(|word| with_argument_file(word, &|name| self.argument_file(name)))
			.flat_map(|text| {
				option_list(&text)
					.map(str::to_owned)
					.chain([text.clone()])
					.collect::<Vec<_>>()
			})
			.collect()
	}

	fn config(&self, path: &Path) -> Option<String> {
		let relative = path.strip_prefix(self.root()).unwrap_or(path);
		let content = self.survey.survey.view.read(relative).ok()??;
		Some(String::from_utf8_lossy(&content).into_owned())
	}

	fn config_set(&self) -> BTreeSet<PathBuf> {
		let owned_list = self.argument_list();
		let argument_list: Vec<&str> = owned_list.iter().map(String::as_str).collect();
		let named_list = named_config_list(&argument_list);
		let mut config_set = BTreeSet::new();
		let mut folder_set: BTreeSet<PathBuf> = self
			.survey
			.file_iter()
			.filter(|_| self.survey.is_file_unit())
			.filter_map(|file| file.path.parent())
			.map(|folder| self.root().join(folder))
			.collect();
		let start = &self.survey.check.directory;
		let _: bool = folder_set.insert(self.root().join(start));
		folder_set.extend(
			argument_list
				.iter()
				.filter(|word| !word.starts_with(OPTION_START))
				.filter_map(|word| self.path_at(start, word.split(TEST_SEPARATOR).next()?)),
		);
		config_set.extend(
			named_list
				.iter()
				.filter_map(|word| self.path_at(start, word)),
		);
		let above_set: BTreeSet<&Path> = folder_set
			.iter()
			.flat_map(|folder| folder.ancestors())
			.collect();
		config_set.extend(
			above_set
				.into_iter()
				.flat_map(|folder| CONFIG_LIST.iter().map(|name| folder.join(name))),
		);
		config_set
	}

	pub(crate) fn new(
		survey: &'plan CheckSurvey<'plan>,
		variable_list: &[(OsString, OsString)],
	) -> Self {
		Self {
			survey,
			variable_map: variable_list
				.iter()
				.map(|(name, value)| {
					(
						name.to_string_lossy().into_owned(),
						value.to_string_lossy().into_owned(),
					)
				})
				.collect(),
			word_list: started_word_list(survey.check),
		}
	}

	fn path_at(&self, start: &Path, word: &str) -> Option<PathBuf> {
		let root = self.root();
		let path = under_root(Path::new(word), root).map_or_else(
			|| root.join(start).join(word),
			|relative| root.join(relative),
		);
		let normal = inside(Path::new(""), path.strip_prefix(TOP).ok()?)?;
		Some(Path::new(TOP).join(normal))
	}

	pub(crate) fn remembered_choice(&self) -> Option<String> {
		remembered_choice(
			&self.word_list,
			&self.variable_map,
			once_with(|| self.config_set())
				.flatten()
				.filter_map(|path| self.config(&path)),
			&|name| self.argument_file(name),
		)
	}

	const fn root(&self) -> &Path {
		self.survey.survey.view.worktree
	}
}

fn filled(argv: &[String], variant: &[String]) -> Vec<String> {
	argv.iter()
		.flat_map(|word| {
			if word == VARIANT_PLACEHOLDER {
				variant.to_vec()
			} else {
				vec![word.clone()]
			}
		})
		.collect()
}

fn named_config<'word>(option: &'word str, next: &'word str) -> Option<&'word str> {
	if option == CONFIG_OPTION {
		return Some(next);
	}
	let letter_text = option
		.strip_prefix(OPTION_START)
		.filter(|text| !text.starts_with(OPTION_START))?;
	let (_, rest) = letter_text.split_once(CONFIG_LETTER)?;
	Some(if rest.is_empty() { next } else { rest })
}

pub(crate) fn named_config_list<'word>(argument_list: &[&'word str]) -> Vec<&'word str> {
	let next_iter = argument_list.iter().copied().skip(1).chain([""]);
	argument_list
		.iter()
		.zip(next_iter)
		.filter_map(|(option, next)| named_config(option, next))
		.collect()
}

fn started_word_list(check: &Check) -> Vec<String> {
	let Kind::Command(command) = &check.kind else {
		return Vec::new();
	};
	let nothing = Vec::new();
	let variant_iter = once(&nothing).chain(&command.variant_list);
	variant_iter
		.flat_map(|variant| filled(&command.argv, variant))
		.collect()
}
