use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::folder_choice::FolderSource;
use crate::own_glob::EXCLUDE_KEY;
use crate::path_choice::PathChoice;
use crate::pattern::is_negated;
use crate::taken_folder::{invented_list, takes_any_name};
use crate::work_folder::nearest_of;
use crate::{DirectoryRule, FILE_PLACEHOLDER, Kind, OwnGlob, UnitRule};

#[derive(Clone, Copy)]
pub(crate) struct JudgedFolder<'text> {
	pub folder_set: &'text BTreeSet<PathBuf>,
	pub source: FolderSource<'text>,
	pub unit: &'text UnitRule,
}

impl JudgedFolder<'_> {
	fn is_needed(self, glob: &OwnGlob, taken_file_list: &[PathBuf]) -> Result<bool, String> {
		if taken_file_list.is_empty() {
			return Ok(false);
		}
		let kept = self
			.source
			.kept(&without(self.source.own_exclude(), glob))?;
		Ok(taken_file_list.iter().any(|path| !kept.leaves_out(path)))
	}

	pub(crate) fn mark_idle(self, kind: &Kind, glob_list: &mut [OwnGlob]) -> Result<(), String> {
		let UnitRule::Directory(unit) = self.unit else {
			return Ok(());
		};
		let mut exclude_list: Vec<&mut OwnGlob> = glob_list
			.iter_mut()
			.filter(|glob| glob.key == EXCLUDE_KEY && !gives_back(glob))
			.collect();
		if exclude_list.is_empty() || is_given_file(kind) {
			return Ok(());
		}
		let taken_list = self.taken_list(unit.rule)?;
		let taken_file_list = self.taken_file_list(&taken_list)?;
		for glob in &mut exclude_list {
			let takes_one = taken_list
				.iter()
				.any(|folder| takes_any_name(folder, |path| glob.rule.selects(path)));
			glob.takes_no_folder = !takes_one && !self.is_needed(glob, &taken_file_list)?;
		}
		Ok(())
	}

	fn taken_file_list(self, taken_list: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
		let kept = self.source.kept(&self.source.own_exclude())?;
		let listed_iter = self
			.source
			.project
			.path_list()
			.iter()
			.filter(|path| {
				taken_list.iter().any(|folder| path.starts_with(folder)) && kept.leaves_out(path)
			})
			.map(|path| path.to_path_buf());
		Ok(listed_iter
			.chain(taken_list.iter().flat_map(|folder| invented_list(folder)))
			.collect())
	}

	fn taken_list(self, rule: DirectoryRule) -> Result<Vec<PathBuf>, String> {
		let is_judged = |folder: &PathBuf| {
			self.folder_set.contains(folder)
				|| (rule == DirectoryRule::Outermost
					&& nearest_of(self.folder_set, folder).is_some())
		};
		Ok(self
			.source
			.folder_set_with(&PathChoice::default())?
			.into_iter()
			.filter(|folder| !is_judged(folder))
			.collect())
	}
}

fn gives_back(glob: &OwnGlob) -> bool {
	glob.rule.condition_list.is_empty() && is_negated(&glob.pattern)
}

fn is_given_file(kind: &Kind) -> bool {
	let Kind::Command(command) = kind else {
		return false;
	};
	command
		.argv_group_list
		.iter()
		.map(|group| &group.argv)
		.chain(&command.variant_list)
		.chain([&command.argv])
		.flatten()
		.any(|argument| argument == FILE_PLACEHOLDER)
}

fn without(mut exclude: PathChoice, glob: &OwnGlob) -> PathChoice {
	if glob.rule.condition_list.is_empty() {
		exclude.glob_list.retain(|text| *text != glob.pattern);
	} else {
		exclude
			.regex_list
			.retain(|regex| regex.text() != glob.pattern);
	}
	exclude
}
