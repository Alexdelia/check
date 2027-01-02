use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use once::KeyEncoder;
use workspace::is_in_store;

use crate::check_survey::CheckSurvey;
use crate::named_file::{named_under_root, under_root, value_list};
use crate::part_draft::{FORMAT_VERSION, PartDraft, part_name};
use crate::project_value::{ProjectValue, Reach};
use crate::run_folder::RunFolder;
use crate::unit_key::push_file;

const FILE: &str = "file";
const FOLDER: &str = "folder";
const FOLDER_DOMAIN: &str = "check folder";
const FOLDER_SEPARATOR: char = '/';
const PLACE_SEPARATOR: &str = ", ";

#[derive(Debug)]
pub(crate) struct NamedPart<'plan> {
	config_set: BTreeSet<PathBuf>,
	folder_set: BTreeSet<PathBuf>,
	named_set: BTreeSet<PathBuf>,
	path_set: BTreeSet<PathBuf>,
	program_set: BTreeSet<PathBuf>,
	survey: &'plan CheckSurvey<'plan>,
}

impl<'plan> NamedPart<'plan> {
	fn add_argument(
		&mut self,
		draft: &mut PartDraft,
		run_folder: &RunFolder<'_>,
		argument: &str,
	) -> io::Result<()> {
		for name in value_list(argument) {
			let inside_list = run_folder.inside_list(name);
			if self.names_folder(name) {
				self.folder_set.extend(
					inside_list
						.iter()
						.filter(|path| self.survey.survey.folder(path).is_some())
						.cloned(),
				);
			}
			self.path_set.extend(inside_list);
			let outside_list = self.add_outside(draft, run_folder, name)?;
			if self.survey.check.recorded {
				draft.leave_to_the_trace(&part_name(FILE, Path::new(name)));
			}
			if outside_list.iter().any(|path| !is_in_store(path)) {
				draft
					.outside
					.insert(part_name(FILE, Path::new(name)), false);
			}
		}
		let root = self.survey.survey.view.worktree;
		self.path_set
			.extend(named_under_root(argument.as_bytes(), root));
		Ok(())
	}

	fn add_outside(
		&self,
		draft: &mut PartDraft,
		run_folder: &RunFolder<'_>,
		name: &str,
	) -> io::Result<Vec<PathBuf>> {
		let mut found_list = Vec::new();
		let root = self.survey.survey.view.worktree;
		let mut text_list = Vec::new();
		for path in run_folder.outside_list(name) {
			if let Ok(outward) = path.strip_prefix(root) {
				let _: bool = draft.outward.path_set.insert(outward.to_path_buf());
			}
			if !self.config_set.contains(&path)
				&& let Some(text) = self.survey.survey.disk_file.value(&path)?
			{
				found_list.push(path);
				text_list.push(text);
			}
		}
		if !text_list.is_empty() {
			draft.add(
				part_name(FILE, Path::new(name)),
				text_list.join(PLACE_SEPARATOR),
			);
		}
		Ok(found_list)
	}

	fn add_program(
		&mut self,
		draft: &mut PartDraft,
		run_folder: &RunFolder<'_>,
		program: &str,
	) -> io::Result<()> {
		let survey = self.survey.survey;
		let path = Path::new(program);
		let is_rooted = under_root(path, survey.view.worktree).is_some();
		if !program.contains(FOLDER_SEPARATOR) || (!is_rooted && path.is_absolute()) {
			return Ok(());
		}
		let inside_list = run_folder.inside_list(program);
		let mut is_found = !self.add_outside(draft, run_folder, program)?.is_empty();
		for candidate in &inside_list {
			is_found |= ProjectValue::find(survey, candidate, Reach::Worktree)?.is_some();
		}
		self.program_set.extend(
			inside_list
				.iter()
				.filter(|candidate| !self.path_set.contains(*candidate))
				.cloned(),
		);
		self.path_set.extend(inside_list);
		if !is_found {
			draft.miss(program);
		}
		Ok(())
	}

	fn add_to(&self, draft: &mut PartDraft) -> io::Result<()> {
		for path in self.path_set.difference(&self.config_set) {
			if !self.survey.check.left_out.takes_from_project(path, true)
				&& !self.survey.is_judged_by_folder(path)
				&& let Some(mut value) =
					ProjectValue::find(self.survey.survey, path, Reach::Worktree)?
			{
				value.is_outside &= !self.program_set.contains(path);
				draft.add_value(FILE, path, value);
				if self.survey.check.recorded && self.named_set.contains(path) {
					draft.leave_to_the_trace(&part_name(FILE, path));
				}
			}
		}
		for folder in &self.folder_set {
			let text = self.folder_text(draft, folder);
			draft.add(part_name(FOLDER, folder), text);
		}
		Ok(())
	}

	pub(crate) fn enters(&self, path: &Path) -> bool {
		self.config_set.contains(path)
			|| (self.path_set.contains(path) && !self.survey.is_judged_by_folder(path))
			|| self
				.folder_set
				.iter()
				.any(|folder| path.starts_with(folder))
	}

	fn folder_text(&self, draft: &mut PartDraft, folder: &Path) -> String {
		let mut encoder = KeyEncoder::new(FOLDER_DOMAIN, FORMAT_VERSION);
		for (position, file) in self.survey.survey.file_list.iter().enumerate() {
			if file.path.starts_with(folder) {
				push_file(&mut encoder, self.survey.link, position, file);
				self.survey
					.link
					.add_outside(position, file.path, &mut draft.outside);
				draft.leave_unkeyed(self.survey.link.unkeyed(position));
			}
		}
		encoder.key().to_string()
	}

	fn names_folder(&self, name: &str) -> bool {
		self.survey.is_file_unit()
			&& (self.survey.check.preset.is_none() || name.contains(FOLDER_SEPARATOR))
	}

	pub(crate) fn of(
		draft: &mut PartDraft,
		survey: &'plan CheckSurvey<'plan>,
		variable_set: &BTreeSet<PathBuf>,
		config_set: BTreeSet<PathBuf>,
	) -> io::Result<Self> {
		let mut named = Self {
			config_set,
			folder_set: BTreeSet::new(),
			named_set: BTreeSet::new(),
			path_set: variable_set.clone(),
			program_set: BTreeSet::new(),
			survey,
		};
		let Some(tool) = &survey.tool else {
			return Ok(named);
		};
		let run_folder = RunFolder::of(survey);
		let argument_list = tool
			.argument_list
			.iter()
			.copied()
			.chain(survey.check.env_map.values().map(String::as_str));
		for argument in argument_list {
			named.add_argument(draft, &run_folder, argument)?;
		}
		named.named_set.clone_from(&named.path_set);
		for program in &tool.program_list {
			named.add_program(draft, &run_folder, program)?;
		}
		named.add_to(draft)?;
		Ok(named)
	}

	pub(crate) fn path_list(&self) -> impl Iterator<Item = &PathBuf> {
		self.path_set.iter()
	}
}
