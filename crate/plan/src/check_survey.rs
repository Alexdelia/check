use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use setting::{Check, FileRule, UnitRule};
use tree::EntryKind;
use verdict::OutsideInput;

use crate::linked_value::LinkedValue;
use crate::literal_input::literal_map;
use crate::part_draft::part_name;
use crate::survey::{Survey, SurveyedFile};
use crate::tool::Tool;

pub(crate) const INPUT: &str = "input";

#[derive(Debug)]
pub(crate) struct CheckSurvey<'plan> {
	pub check: &'plan Check,
	pub link: &'plan LinkedValue,
	pub literal_map: BTreeMap<PathBuf, String>,
	pub position_list: Vec<usize>,
	pub survey: &'plan Survey<'plan>,
	pub tool: Option<Tool<'plan>>,
	pub unit_folder_list: Vec<&'plan Path>,
}

impl<'plan> CheckSurvey<'plan> {
	pub(crate) fn file(&self, position: usize) -> Option<&'plan SurveyedFile<'plan>> {
		self.survey.file_list.get(position)
	}

	pub(crate) fn file_iter(&self) -> impl Iterator<Item = &'plan SurveyedFile<'plan>> {
		self.position_list
			.iter()
			.filter_map(|position| self.file(*position))
	}

	pub(crate) fn folder_reads(&self, folder: &Path, path: &Path) -> bool {
		path.starts_with(folder)
			|| self
				.unit_folder_of(path)
				.is_none_or(|nearest| folder.starts_with(nearest))
	}

	pub(crate) fn holds_nothing(&self) -> bool {
		if self.check.recorded {
			false
		} else if self.is_directory_unit() {
			self.unit_folder_list.is_empty()
		} else {
			self.position_list.is_empty() && (self.is_file_unit() || self.literal_map.is_empty())
		}
	}

	pub(crate) const fn is_directory_unit(&self) -> bool {
		!matches!(self.check.unit, UnitRule::File | UnitRule::Project)
	}

	pub(crate) fn is_file_unit(&self) -> bool {
		self.check.unit == UnitRule::File
	}

	pub(crate) fn is_judged_by_folder(&self, path: &Path) -> bool {
		self.is_directory_unit() && self.reads(path)
	}

	pub(crate) fn new(check: &'plan Check, survey: &'plan Survey<'plan>) -> io::Result<Self> {
		let position_list = if check.unit == UnitRule::File {
			survey.unit_file_list(&check.file)
		} else {
			check.input.as_ref().map_or_else(
				|| (0..survey.file_list.len()).collect(),
				|rule| survey.input_list(rule),
			)
		};
		Ok(Self {
			check,
			link: survey.linked_value()?,
			literal_map: check
				.input
				.as_ref()
				.map_or_else(|| Ok(BTreeMap::new()), |rule| literal_map(rule, survey))?,
			position_list,
			survey,
			tool: Tool::of_kind(&check.kind),
			unit_folder_list: unit_folder_list(&check.unit, survey),
		})
	}

	pub(crate) fn outside(&self) -> OutsideInput {
		let mut outside = OutsideInput::default();
		for path in self.literal_map.keys() {
			outside.insert(part_name(INPUT, path), false);
		}
		for position in &self.position_list {
			if let Some(file) = self.file(*position) {
				self.link.add_outside(*position, file.path, &mut outside);
			}
		}
		outside
	}

	pub(crate) fn reader_list<'path>(&'path self, path: &'path Path) -> Vec<&'path Path> {
		self.reads(path)
			.then_some(path)
			.into_iter()
			.chain(
				self.position_list
					.iter()
					.filter(|position| self.link.follows(**position, path))
					.filter_map(|position| self.file(*position))
					.map(|link| link.path),
			)
			.collect()
	}

	pub(crate) fn reads(&self, path: &Path) -> bool {
		self.survey.position(path).map_or_else(
			|| {
				self.check
					.input
					.as_ref()
					.is_none_or(|rule| might_select(rule, path))
			},
			|position| self.position_list.binary_search(&position).is_ok(),
		)
	}

	pub(crate) fn tracks_nothing_unseen(&self) -> bool {
		let is_own = self.check.preset.is_none();
		let uses_nix = self.tool.as_ref().is_some_and(Tool::uses_nix);
		!self.is_file_unit() && (is_own || uses_nix)
	}

	fn unit_folder_of<'path>(&self, path: &'path Path) -> Option<&'path Path> {
		path.ancestors()
			.skip(1)
			.find(|folder| self.unit_folder_list.binary_search(folder).is_ok())
	}
}

pub(crate) fn might_select(rule: &FileRule, path: &Path) -> bool {
	rule.selects_kept(path) || rule.needs_shebang(path, true)
}

fn unit_folder_list<'view>(unit: &UnitRule, survey: &Survey<'view>) -> Vec<&'view Path> {
	let UnitRule::Directory { marker } = unit else {
		return Vec::new();
	};
	let depth = Path::new(marker).components().count();
	let mut folder_list: Vec<&Path> = survey
		.file_list
		.iter()
		.filter(|file| file.entry.kind != EntryKind::Submodule && file.path.ends_with(marker))
		.filter_map(|file| file.path.ancestors().nth(depth))
		.collect();
	folder_list.sort_unstable();
	folder_list
}
