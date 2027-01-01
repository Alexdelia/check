use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use workspace::is_in_store;

use crate::check_survey::CheckSurvey;
use crate::part_draft::{PartDraft, part_name};
use crate::project_value::{ProjectValue, Reach};
use crate::repo_path::inside;

const CONFIG: &str = "config";
const PLACE_SEPARATOR: &str = ", ";
const RUST_CONFIG_LIST: [&str; 4] = [
	".cargo/config",
	".cargo/config.toml",
	"rust-toolchain",
	"rust-toolchain.toml",
];

#[derive(Debug)]
pub(crate) struct FoundConfig<'plan> {
	above_set: BTreeSet<&'plan Path>,
	inside_set: BTreeSet<&'plan Path>,
	needed_list: Vec<bool>,
	survey: &'plan CheckSurvey<'plan>,
	unlisted_list: Vec<&'plan Path>,
}

impl<'plan> FoundConfig<'plan> {
	fn add_above(&self, draft: &mut PartDraft) -> io::Result<()> {
		let survey = self.survey.survey;
		draft
			.outward
			.above_set
			.extend(self.above_set.iter().map(|name| name.to_path_buf()));
		for name in &self.above_set {
			let mut found = Vec::new();
			for folder in survey.view.worktree.ancestors().skip(1) {
				found.extend(survey.disk_file.value(&folder.join(name))?);
			}
			if !found.is_empty() {
				let part = part_name(CONFIG, &Path::new("..").join(name));
				draft.outside.insert(part.clone(), false);
				draft.add(part, found.join(PLACE_SEPARATOR));
			}
		}
		Ok(())
	}

	fn add_inside(&self, draft: &mut PartDraft) -> io::Result<()> {
		let survey = self.survey.survey;
		let reach = if survey.view.is_disk {
			Reach::Place
		} else {
			Reach::Listing
		};
		for name in &self.inside_set {
			let listed = survey
				.name_index()
				.folder_list(name)
				.into_iter()
				.filter(|position| self.is_needed(*position))
				.filter_map(|position| survey.folder_list.get(position))
				.map(|folder| folder.path);
			for folder in listed.chain(self.unlisted_list.iter().copied()) {
				let path = folder.join(name);
				if !self.survey.is_judged_by_folder(&path)
					&& let Some(value) = ProjectValue::find(survey, &path, reach)?
				{
					draft.add_value(CONFIG, &path, value);
				}
			}
		}
		Ok(())
	}

	pub(crate) fn add_to(&self, draft: &mut PartDraft) -> io::Result<()> {
		self.add_inside(draft)?;
		self.add_above(draft)
	}

	pub(crate) fn enters(&self, path: &Path) -> bool {
		!self.survey.is_judged_by_folder(path)
			&& self.inside_set.iter().any(|name| {
				path.ends_with(name)
					&& path
						.ancestors()
						.nth(name.components().count())
						.is_some_and(|folder| self.is_folder_needed(folder))
			})
	}

	pub(crate) fn folder_list(&self) -> Vec<PathBuf> {
		if self.inside_set.is_empty() {
			return Vec::new();
		}
		self.survey
			.survey
			.folder_list
			.iter()
			.enumerate()
			.filter(|(position, _)| self.is_needed(*position))
			.map(|(_, folder)| folder.path.to_path_buf())
			.collect()
	}

	fn is_folder_needed(&self, folder: &Path) -> bool {
		self.survey.survey.folder(folder).map_or_else(
			|| self.unlisted_list.contains(&folder),
			|position| self.is_needed(position),
		)
	}

	fn is_needed(&self, position: usize) -> bool {
		self.needed_list.get(position).is_some_and(|needed| *needed)
	}

	fn need(&mut self, folder: usize) {
		let mut next = Some(folder);
		while let Some(position) = next {
			match self.needed_list.get_mut(position) {
				Some(needed) if !*needed => *needed = true,
				_ => return,
			}
			next = self
				.survey
				.survey
				.folder_list
				.get(position)
				.and_then(|found| found.parent);
		}
	}

	pub(crate) fn new(survey: &'plan CheckSurvey<'plan>) -> Self {
		let mut found = Self {
			above_set: BTreeSet::new(),
			inside_set: BTreeSet::new(),
			needed_list: vec![false; survey.survey.folder_list.len()],
			survey,
			unlisted_list: Vec::new(),
		};
		let Some(tool) = &survey.tool else {
			return found;
		};
		found
			.inside_set
			.extend(tool.config_name_list.iter().map(Path::new));
		if tool.uses_rust() {
			found.inside_set.extend(RUST_CONFIG_LIST.map(Path::new));
		}
		if survey.check.preset.is_none() {
			found.above_set.extend(RUST_CONFIG_LIST.map(Path::new));
		}
		found.above_set.extend(&found.inside_set);
		for file in survey.file_iter() {
			found.need(file.folder);
		}
		for folder in survey.check.directory.ancestors() {
			match survey.survey.folder(folder) {
				Some(position) => found.need(position),
				None => found.unlisted_list.push(folder),
			}
		}
		found
	}
}

pub(crate) fn add_given_config(
	draft: &mut PartDraft,
	survey: &CheckSurvey<'_>,
) -> io::Result<BTreeSet<PathBuf>> {
	let root = survey.survey.view.worktree;
	let mut given_set = BTreeSet::new();
	let given_list = survey
		.tool
		.as_ref()
		.map_or(&[][..], |tool| &tool.config_path_list);
	for given in given_list {
		let path = given.strip_prefix(root).unwrap_or(given);
		if inside(Path::new(""), path).is_none() && path.is_relative() {
			let _: bool = draft.outward.path_set.insert(path.to_path_buf());
		}
		let is_found = if path.is_absolute() {
			let found = survey.survey.disk_file.value(path)?;
			let is_there = found.is_some();
			if let Some(text) = found {
				let part = part_name(CONFIG, path);
				if !is_in_store(path) {
					draft.outside.insert(part.clone(), false);
				}
				draft.add(part, text);
			}
			is_there
		} else {
			let found = ProjectValue::find(survey.survey, path, Reach::Worktree)?;
			let is_there = found.is_some();
			if let Some(value) = found {
				draft.add_value(CONFIG, path, value);
			}
			is_there
		};
		if !is_found {
			draft.miss(&path.to_string_lossy());
		}
		let _: bool = given_set.insert(path.to_path_buf());
	}
	Ok(given_set)
}
