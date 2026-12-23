use std::sync::Arc;

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::glob_cache::GlobCache;
use crate::origin::Origin;
use crate::{FileRule, PartialExclude, Preset, PresetFile, SettingError, UnitRule};

const EVERY_FILE: &str = "**";

#[derive(Clone, Debug)]
pub(crate) struct Selection {
	pub file: FileRule,
	pub input: Option<FileRule>,
	pub unit: UnitRule,
}

impl Selection {
	pub(crate) fn find(
		table: &CheckTable<'_>,
		value: &CheckValue,
		origin: &Origin<'_>,
		(cache, global_exclude): (&GlobCache, &Arc<PartialExclude>),
	) -> Result<Self, SettingError> {
		let unit = unit(table, value, origin)?;
		let source = Source {
			cache,
			global_exclude,
			preset: origin.preset(),
			value,
		};
		let found = if unit == UnitRule::File {
			source.per_file(unit)
		} else {
			source.per_project(unit)
		};
		found.map_err(|cause| table.place.error(cause))
	}
}

#[derive(Clone, Copy, Debug)]
struct Source<'text> {
	cache: &'text GlobCache,
	global_exclude: &'text Arc<PartialExclude>,
	preset: Option<&'text Preset>,
	value: &'text CheckValue,
}

impl Source<'_> {
	fn per_file(self, unit: UnitRule) -> Result<Selection, String> {
		let file = match (self.value.file.as_deref(), self.preset) {
			(Some(include), Some(preset)) => FileRule {
				text: preset.file.text,
				..self.rule(include, &owned(preset.file.exclude))?
			},
			(Some(include), None) => self.rule(include, &[])?,
			(None, Some(preset)) => self.preset_rule(preset)?,
			(None, None) => self.rule(&owned(&[EVERY_FILE]), &[])?,
		};
		let input = self
			.value
			.input
			.as_deref()
			.map(|include| self.rule(include, &[]))
			.transpose()?;
		Ok(Selection { file, input, unit })
	}

	fn per_project(self, unit: UnitRule) -> Result<Selection, String> {
		let input = match (self.value.input.as_deref(), self.preset) {
			(Some(include), Some(preset)) if !reads_every_file(preset.file) => FileRule {
				addition: Some(Box::new(self.rule(include, &[])?)),
				..self.preset_rule(preset)?
			},
			(Some(include), _) => self.rule(include, &[])?,
			(None, Some(preset)) => self.preset_rule(preset)?,
			(None, None) => self.rule(&owned(&[EVERY_FILE]), &[])?,
		};
		Ok(Selection {
			file: FileRule::default(),
			input: Some(input),
			unit,
		})
	}

	fn preset_rule(self, preset: &Preset) -> Result<FileRule, String> {
		let file = preset.file;
		Ok(FileRule {
			shebang_list: owned(file.shebang),
			text: file.text,
			..self.rule(&owned(file.include), &owned(file.exclude))?
		})
	}

	fn rule(self, include: &[String], preset_exclude: &[String]) -> Result<FileRule, String> {
		let own = self.value.exclude.as_deref().unwrap_or_default();
		FileRule::layered(
			self.cache,
			include,
			&[preset_exclude, own],
			self.global_exclude,
		)
	}
}

fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|&text| text.to_owned()).collect()
}

fn reads_every_file(file: PresetFile) -> bool {
	file.exclude.is_empty() && file.include.contains(&EVERY_FILE)
}

fn unit(
	table: &CheckTable<'_>,
	value: &CheckValue,
	origin: &Origin<'_>,
) -> Result<UnitRule, SettingError> {
	let base = match *origin {
		Origin::Command(_) if value.file.is_none() => UnitRule::Project,
		Origin::Command(_) | Origin::Format(_) => UnitRule::File,
		Origin::Preset(preset) => preset.unit.into(),
	};
	if let Some(entry) = table.entry_map.get("file")
		&& base == UnitRule::Project
	{
		let reads_part = origin
			.preset()
			.is_some_and(|preset| !reads_every_file(preset.file));
		return Err(entry
			.key_error(format!(
				"key 'file' has no meaning on '{name}', which gives 1 verdict for the project",
				name = table.name
			))
			.with_help(if reads_part {
				"add files it reads with 'input', take files away with 'exclude'"
			} else {
				"say which files it reads with 'input'"
			}));
	}
	let (Some(entry), Some(marker)) = (table.entry_map.get("marker"), value.marker.as_ref()) else {
		return Ok(base);
	};
	if base == UnitRule::File {
		return Err(entry
			.key_error(format!(
				"key 'marker' has no meaning on '{name}', which gives 1 verdict per file",
				name = table.name
			))
			.with_help("a command with 'marker' takes 'input', not 'file'"));
	}
	if value.directory.is_some() {
		return Err(entry
			.key_error("'marker' and 'directory' both say where the command runs")
			.with_help("keep 1 of them"));
	}
	Ok(UnitRule::Directory {
		marker: marker.clone(),
	})
}
