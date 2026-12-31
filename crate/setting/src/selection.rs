use std::sync::Arc;

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::glob_cache::GlobCache;
use crate::input_key::verify_input;
use crate::input_value::InputValue;
use crate::origin::Origin;
use crate::own_glob::own_glob_list;
use crate::pattern::is_negated;
use crate::preset_scope::{include_list, named_glob_list, reads_every_file};
use crate::project_view::ProjectView;
use crate::unit_rule::unit_rule;
use crate::{FileRule, OwnGlob, PartialExclude, Preset, PresetReach, SettingError, UnitRule};

const EVERY_FILE: &str = "**";
const NEGATION: char = '!';

#[derive(Clone, Debug)]
pub(crate) struct Selection {
	pub exclude_list: Vec<PartialExclude>,
	pub file: FileRule,
	pub glob_list: Vec<OwnGlob>,
	pub input: Option<FileRule>,
	pub recorded: bool,
	pub unit: UnitRule,
}

#[derive(Clone, Copy)]
pub(crate) struct SelectionSource<'text> {
	pub cache: &'text GlobCache,
	pub global_exclude: &'text Arc<PartialExclude>,
	pub origin: Origin<'text>,
	pub project: &'text ProjectView<'text>,
	pub reach: &'text PresetReach,
	pub value: &'text CheckValue,
}

impl SelectionSource<'_> {
	fn exclude_list(self) -> Result<Vec<PartialExclude>, String> {
		let taken: Vec<String> = self
			.value
			.file
			.iter()
			.flatten()
			.chain(self.given())
			.filter_map(|text| text.strip_prefix(NEGATION))
			.map(str::to_owned)
			.collect();
		[
			taken.as_slice(),
			self.value.exclude.as_deref().unwrap_or_default(),
		]
		.into_iter()
		.filter(|text_list| !text_list.is_empty())
		.map(|text_list| PartialExclude::build(self.cache, text_list))
		.collect()
	}

	fn file(self) -> Result<FileRule, String> {
		let global_exclude = self.global_exclude;
		match (self.value.file.as_deref(), self.origin.preset()) {
			(Some(include), Some(preset)) => Ok(FileRule {
				text: preset.file.text,
				..self.rule(include, &owned(preset.file.exclude), global_exclude)?
			}),
			(Some(include), None) => self.rule(include, &[], global_exclude),
			(None, Some(preset)) => Ok(FileRule {
				path_set: self.reach.path_set.clone(),
				shebang_list: owned(preset.file.shebang),
				text: preset.file.text,
				..self.rule(
					&owned(preset.file.include),
					&owned(preset.file.exclude),
					global_exclude,
				)?
			}),
			(None, None) => self.rule(&owned(&[EVERY_FILE]), &[], global_exclude),
		}
	}

	fn file_input(self) -> Result<Option<FileRule>, String> {
		let given = self.given();
		let own = (!given.is_empty())
			.then(|| self.input_rule(given, &[]))
			.transpose()?;
		match self.origin.preset() {
			Some(preset) if !self.reach.input_list.is_empty() => {
				self.reach_rule(preset, own).map(Some)
			}
			_ => Ok(own),
		}
	}

	pub(crate) fn find(self, table: &CheckTable<'_>) -> Result<Selection, SettingError> {
		let unit = unit_rule(table, self.value, &self.origin)?;
		verify_input(table, self.value, &self.origin, (self.project, &unit))?;
		let (file, input) = if unit == UnitRule::File {
			self.file().and_then(|file| Ok((file, self.file_input()?)))
		} else {
			self.project_input()
				.map(|input| (FileRule::default(), Some(input)))
		}
		.map_err(|cause| table.place.error(cause))?;
		Ok(Selection {
			exclude_list: self
				.exclude_list()
				.map_err(|cause| table.place.error(cause))?,
			file,
			glob_list: own_glob_list(self.cache, table)?,
			input,
			recorded: self.value.input == Some(InputValue::Recorded),
			unit,
		})
	}

	fn given(&self) -> &[String] {
		self.value
			.input
			.as_ref()
			.map_or(&[], InputValue::pattern_list)
	}

	fn input_rule(self, include: &[String], preset_exclude: &[String]) -> Result<FileRule, String> {
		self.rule(include, preset_exclude, &Arc::default())
	}

	fn part_input(self, preset: &Preset) -> Result<FileRule, String> {
		let (taken, added): (Vec<String>, Vec<String>) = self
			.given()
			.iter()
			.cloned()
			.partition(|text| is_negated(text));
		let reach = self.reach;
		let include = [include_list(preset.file, reach), taken.clone()].concat();
		let exclude = if reach.whole || (reach.named && !self.project.is_listed()) {
			&[]
		} else {
			preset.file.exclude
		};
		let base = FileRule {
			setting_file_set: self.project.left_out_setting_set(exclude),
			shebang_list: owned(preset.file.shebang),
			text: preset.file.text,
			..self.input_rule(&include, &owned(exclude))?
		};
		let addition = [
			added,
			named_glob_list(preset.file, self.project, reach),
			reach.input_list.clone(),
		]
		.concat();
		if addition.is_empty() {
			return Ok(base);
		}
		Ok(FileRule {
			addition: Some(Box::new(self.input_rule(&[addition, taken].concat(), &[])?)),
			..base
		})
	}

	fn project_input(self) -> Result<FileRule, String> {
		match self.origin.preset() {
			Some(preset) if !reads_every_file(preset.file) => self.part_input(preset),
			_ if self.given().is_empty() => self.input_rule(&owned(&[EVERY_FILE]), &[]),
			_ => self.input_rule(self.given(), &[]),
		}
	}

	fn reach_rule(self, preset: &Preset, own: Option<FileRule>) -> Result<FileRule, String> {
		let include = [
			owned(preset.file.include),
			self.value.file.clone().unwrap_or_default(),
			self.reach.input_list.clone(),
		]
		.concat();
		Ok(FileRule {
			addition: own.map(Box::new),
			shebang_list: owned(preset.file.shebang),
			..FileRule::layered(self.cache, &include, &[], &Arc::default())?
		})
	}

	fn rule(
		self,
		include: &[String],
		preset_exclude: &[String],
		global_exclude: &Arc<PartialExclude>,
	) -> Result<FileRule, String> {
		let own = self.value.exclude.as_deref().unwrap_or_default();
		FileRule::layered(self.cache, include, &[preset_exclude, own], global_exclude)
	}
}

fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|&text| text.to_owned()).collect()
}
