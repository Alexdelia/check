use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::folder_choice::FolderSource;
use crate::own_glob::EXCLUDE_KEY;
use crate::path_choice::PathChoice;
use crate::pattern::is_negated;
use crate::taken_folder::{invented_list, takes_any_name};
use crate::work_folder::nearest_of;
use crate::{DirectoryRule, Kind, OwnGlob, UnitRule};

#[derive(Clone, Copy)]
pub(crate) struct JudgedFolder<'text> {
	pub folder_set: &'text BTreeSet<PathBuf>,
	pub source: FolderSource<'text>,
	pub unit: &'text UnitRule,
}

impl JudgedFolder<'_> {
	pub(crate) fn mark_idle(self, kind: &Kind, glob_list: &mut [OwnGlob]) -> Result<(), String> {
		let UnitRule::Directory(unit) = self.unit else {
			return Ok(());
		};
		let exclude_list: Vec<&mut OwnGlob> = glob_list
			.iter_mut()
			.filter(|glob| glob.key == EXCLUDE_KEY && !gives_back(glob))
			.collect();
		if exclude_list.is_empty() || kind.is_given_file() {
			return Ok(());
		}
		let taken_list = self.taken_list(unit.rule)?;
		let mut helper_list: Vec<&mut OwnGlob> = exclude_list
			.into_iter()
			.filter(|glob| {
				!taken_list
					.iter()
					.any(|folder| takes_any_name(folder, |path| takes(glob, path)))
			})
			.collect();
		if helper_list.is_empty() {
			return Ok(());
		}
		let open_list = self.open_file_list(&taken_list, &helper_list)?;
		mark_replaced(&mut helper_list, &open_list);
		Ok(())
	}

	fn open_file_list(
		self,
		taken_list: &[PathBuf],
		helper_list: &[&mut OwnGlob],
	) -> Result<Vec<PathBuf>, String> {
		if taken_list.is_empty() {
			return Ok(Vec::new());
		}
		let own_exclude = self.source.own_exclude();
		let whole = self.source.kept(&own_exclude)?;
		let alone = self.source.kept(&without(own_exclude, helper_list))?;
		let listed_iter = self
			.source
			.project
			.path_list()
			.iter()
			.filter(|path| taken_list.iter().any(|folder| path.starts_with(folder)))
			.map(|path| path.to_path_buf());
		Ok(listed_iter
			.chain(taken_list.iter().flat_map(|folder| invented_list(folder)))
			.filter(|path| whole.leaves_out(path) && !alone.leaves_out(path))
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

fn mark_replaced(helper_list: &mut [&mut OwnGlob], open_list: &[PathBuf]) {
	let mut cover_list: Vec<(&PathBuf, usize)> = open_list
		.iter()
		.map(|path| {
			let count = helper_list.iter().filter(|glob| takes(glob, path)).count();
			(path, count)
		})
		.collect();
	for glob in helper_list {
		let mut own_list: Vec<&mut usize> = cover_list
			.iter_mut()
			.filter(|(path, _)| takes(glob, path))
			.map(|(_, count)| count)
			.collect();
		glob.takes_no_folder = own_list.iter().all(|count| **count > 1);
		if glob.takes_no_folder {
			for count in &mut own_list {
				**count = count.saturating_sub(1);
			}
		}
	}
}

fn takes(glob: &OwnGlob, path: &Path) -> bool {
	glob.rule.selects(path)
		&& glob
			.rule
			.condition_list
			.iter()
			.all(|regex| regex.finds(path) == Some(true))
}

fn without(mut exclude: PathChoice, helper_list: &[&mut OwnGlob]) -> PathChoice {
	let pattern_set = |is_regex: bool| -> BTreeSet<&str> {
		helper_list
			.iter()
			.filter(|glob| glob.rule.condition_list.is_empty() != is_regex)
			.map(|glob| glob.pattern.as_str())
			.collect()
	};
	let (plain_set, regex_set) = (pattern_set(false), pattern_set(true));
	exclude
		.glob_list
		.retain(|text| !plain_set.contains(text.as_str()));
	exclude
		.regex_list
		.retain(|regex| !regex_set.contains(regex.text()));
	exclude
}
