use std::sync::Arc;

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::glob_cache::GlobCache;
use crate::input_key::verify_input;
use crate::input_value::InputValue;
use crate::origin::Origin;
use crate::own_glob::own_glob_list;
use crate::path_choice::PathChoice;
use crate::pattern::{is_negated, pattern_list};
use crate::preset_scope::{include_list, named_glob_list, reads_every_file};
use crate::project_view::ProjectView;
use crate::script_glob::script_glob_list;
use crate::unit_rule::unit_rule;
use crate::{
	FileRule, LeftOut, OwnGlob, PartialExclude, PatternSet, Preset, PresetReach, SettingError,
	UnitRule,
};

const EVERY_FILE: &str = "**";
const NEGATION: char = '!';

#[derive(Clone, Debug)]
pub(crate) struct Selection {
	pub counted: Option<FileRule>,
	pub exclude_list: Vec<PartialExclude>,
	pub file: FileRule,
	pub glob_list: Vec<OwnGlob>,
	pub input: Option<FileRule>,
	pub left_out: LeftOut,
	pub own_exclude: PartialExclude,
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
	fn added_list(self) -> Vec<String> {
		not_negated(self.given())
	}

	fn counted(self, recorded: bool) -> Result<Option<FileRule>, String> {
		if !recorded || self.added_list().is_empty() {
			return Ok(None);
		}
		self.input_rule(self.given(), &[]).map(Some)
	}

	fn exclude_list(self, unit: &UnitRule, recorded: bool) -> Result<Vec<PartialExclude>, String> {
		let takes_folder = matches!(unit, UnitRule::Directory(_));
		let taken = without_sign(self.named_list().iter().chain(self.given()));
		[
			PathChoice::from(taken),
			self.value
				.exclude
				.clone()
				.filter(|_| !recorded && !takes_folder)
				.unwrap_or_default(),
		]
		.iter()
		.filter(|choice| !choice.is_empty())
		.map(|choice| PartialExclude::build(self.cache, choice))
		.collect()
	}

	fn file(self) -> Result<FileRule, String> {
		let named_list = self.named_list();
		let keeps_name = named_list.iter().all(|text| is_negated(text));
		let with_named = |own: &[&str]| [owned(own), named_list.to_vec()].concat();
		let rule = match (keeps_name, self.origin.preset()) {
			(true, None) => self.given_rule(&with_named(&[EVERY_FILE]), &[])?,
			(true, Some(preset)) => FileRule {
				path_set: self.reach.path_set.clone(),
				shebang_list: owned(preset.file.shebang),
				text: preset.file.text,
				..self.given_rule(&with_named(preset.file.include), preset.file.exclude)?
			},
			(false, None) => self.given_rule(named_list, &[])?,
			(false, Some(preset)) => FileRule {
				script_folder: Some(PatternSet::build(
					self.cache,
					&pattern_list(&script_glob_list(named_list)?)?,
				)?),
				shebang_list: owned(preset.file.shebang),
				text: preset.file.text,
				..self.given_rule(named_list, preset.file.exclude)?
			},
		};
		Ok(FileRule {
			condition_list: self
				.value
				.file
				.as_ref()
				.map_or_else(Vec::new, |file| file.regex_list.clone()),
			..rule
		})
	}

	fn file_input(self) -> Result<Option<FileRule>, String> {
		let added_list = self.added_list();
		let taken_list = self.taken_list();
		let own = if added_list.is_empty() {
			None
		} else {
			Some(self.input_rule(&[added_list, taken_list.clone()].concat(), &[])?)
		};
		match self.origin.preset() {
			Some(preset) if !self.reach.input_list.is_empty() => {
				self.reach_rule(preset, own, taken_list).map(Some)
			}
			None if own.is_none() && !taken_list.is_empty() => self.other_input().map(Some),
			_ => Ok(own),
		}
	}

	pub(crate) fn find(self, table: &CheckTable<'_>) -> Result<Selection, SettingError> {
		let unit = unit_rule(table, self.value, &self.origin)?;
		verify_input(table, self.value, &self.origin, (self.project, &unit))?;
		let recorded = unit == UnitRule::Project && matches!(self.origin, Origin::Command(_));
		let (file, input) = match unit {
			UnitRule::Directory(_) => self
				.file()
				.and_then(|file| Ok((file, Some(self.project_input(recorded)?)))),
			UnitRule::File => self.file().and_then(|file| Ok((file, self.file_input()?))),
			UnitRule::Project => self
				.project_input(recorded)
				.map(|input| (FileRule::default(), Some(input))),
		}
		.map_err(|cause| table.place.error(cause))?;
		Ok(Selection {
			counted: self
				.counted(recorded)
				.map_err(|cause| table.place.error(cause))?,
			exclude_list: self
				.exclude_list(&unit, recorded)
				.map_err(|cause| table.place.error(cause))?,
			file,
			glob_list: own_glob_list(self.cache, table, self.value, &unit)?,
			input,
			left_out: self
				.left_out(recorded)
				.map_err(|cause| table.place.error(cause))?,
			own_exclude: self
				.own_exclude()
				.map_err(|cause| table.place.error(cause))?,
			recorded,
			unit,
		})
	}

	fn given(&self) -> &[String] {
		self.value
			.input
			.as_ref()
			.map_or(&[], InputValue::pattern_list)
	}

	fn given_rule(self, include: &[String], preset_exclude: &[&str]) -> Result<FileRule, String> {
		let own = self.value.exclude.clone().unwrap_or_default();
		FileRule::layered(
			self.cache,
			include,
			&[&PathChoice::from(owned(preset_exclude)), &own],
			self.global_exclude,
		)
	}

	fn input_rule(self, include: &[String], preset_exclude: &[&str]) -> Result<FileRule, String> {
		FileRule::layered(
			self.cache,
			include,
			&[&PathChoice::from(owned(preset_exclude))],
			&Arc::default(),
		)
	}

	fn left_out(self, recorded: bool) -> Result<LeftOut, String> {
		if !recorded {
			return Ok(LeftOut::default());
		}
		LeftOut::build(self.cache, &without_sign(self.given().iter()))
	}

	fn named_list(&self) -> &[String] {
		self.value
			.file
			.as_ref()
			.map_or(&[], |file| file.glob_list.as_slice())
	}

	fn other_input(self) -> Result<FileRule, String> {
		self.input_rule(&[owned(&[EVERY_FILE]), self.taken_list()].concat(), &[])
	}

	fn own_exclude(self) -> Result<PartialExclude, String> {
		PartialExclude::build(self.cache, &self.value.exclude.clone().unwrap_or_default())
	}

	fn part_input(self, preset: &Preset) -> Result<FileRule, String> {
		let taken = self.taken_list();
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
			..self.input_rule(&include, exclude)?
		};
		let addition = [
			self.added_list(),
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

	fn project_input(self, recorded: bool) -> Result<FileRule, String> {
		match self.origin.preset() {
			Some(preset) if !reads_every_file(preset.file) => self.part_input(preset),
			_ if recorded || self.added_list().is_empty() => self.other_input(),
			_ => self.input_rule(self.given(), &[]),
		}
	}

	fn reach_rule(
		self,
		preset: &Preset,
		own: Option<FileRule>,
		taken_list: Vec<String>,
	) -> Result<FileRule, String> {
		let include = [
			owned(preset.file.include),
			not_negated(self.named_list()),
			self.reach.input_list.clone(),
			taken_list,
		]
		.concat();
		Ok(FileRule {
			addition: own.map(Box::new),
			shebang_list: owned(preset.file.shebang),
			..self.input_rule(&include, &[])?
		})
	}

	fn taken_list(self) -> Vec<String> {
		self.given()
			.iter()
			.filter(|text| is_negated(text))
			.cloned()
			.collect()
	}
}

fn not_negated(text_list: &[String]) -> Vec<String> {
	text_list
		.iter()
		.filter(|text| !is_negated(text))
		.cloned()
		.collect()
}

fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|&text| text.to_owned()).collect()
}

fn without_sign<'text>(text_iter: impl Iterator<Item = &'text String>) -> Vec<String> {
	text_iter
		.filter_map(|text| text.strip_prefix(NEGATION))
		.map(str::to_owned)
		.collect()
}
