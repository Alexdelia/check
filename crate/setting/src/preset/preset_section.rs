use crate::SettingError;
use crate::closest::suggestion;
use crate::config_name::ConfigName;
use crate::entry::Entry;
use crate::key::KeyPlace;
use crate::merged::section;
use crate::preset::exclude_given::ExcludeGiven;
use crate::preset::preset_code::PresetKindName;
use crate::{DirectoryRule, FormatAnswer, PresetUnit, TooOld};

const EVERY_FILE: &str = "**";
const UNIT_LIST: [(&str, PresetUnit); 2] =
	[("file", PresetUnit::File), ("folder", PresetUnit::Folder)];

#[derive(Debug, Default)]
pub(super) struct PresetSection {
	pub also_read: Vec<String>,
	pub answer: FormatAnswer,
	pub config: Vec<ConfigName>,
	pub config_flag: Option<String>,
	pub config_given: bool,
	pub config_word: Vec<String>,
	pub copied: bool,
	pub exclude_given: Option<ExcludeGiven>,
	pub home: Vec<String>,
	pub kind: Option<PresetKindName>,
	pub listing: Vec<String>,
	pub optional_program: Vec<String>,
	pub package_env: Vec<String>,
	pub shebang: Vec<String>,
	pub start: Option<DirectoryRule>,
	pub target_key: Vec<String>,
	pub text: bool,
	pub unit: Option<PresetUnit>,
}

impl PresetSection {
	pub(super) fn read(entry: &Entry<'_>) -> Result<Self, SettingError> {
		let mut found = Self::default();
		for (key, value) in section(entry, KeyPlace::Preset)? {
			match key {
				"also_read" => found.also_read = value.filled_string_list()?,
				"blank_is_ignored" => found.answer.blank_is_ignored = value.boolean()?,
				"config" => {
					found.config = value
						.filled_string_list()?
						.iter()
						.map(|text| ConfigName::parse(text))
						.collect();
				}
				"config_flag" => found.config_flag = Some(value.text()?),
				"config_given" => found.config_given = value.boolean()?,
				"config_word" => found.config_word = value.filled_string_list()?,
				"copied" => found.copied = value.boolean()?,
				"exclude_given" => found.exclude_given = Some(exclude_given(&value)?),
				"home" => found.home = value.filled_string_list()?,
				"kind" => found.kind = Some(chosen(&value, &PresetKindName::LIST)?),
				"listing" if value.boolean()? => found.listing = vec![EVERY_FILE.to_owned()],
				"listing" => found.listing = Vec::new(),
				"optional_program" => found.optional_program = value.filled_string_list()?,
				"package_env" => found.package_env = value.filled_string_list()?,
				"shebang" => found.shebang = value.filled_string_list()?,
				"start" => found.start = Some(chosen(&value, &DirectoryRule::LIST)?),
				"target_key" => found.target_key = value.filled_string_list()?,
				"text" => found.text = value.boolean()?,
				"too_old" => found.answer.too_old = Some(too_old(&value)?),
				_ => found.unit = Some(chosen(&value, &UNIT_LIST)?),
			}
		}
		Ok(found)
	}
}

fn chosen<T>(entry: &Entry<'_>, choice_list: &[(&str, T)]) -> Result<T, SettingError>
where
	T: Copy,
{
	let wanted = entry.string()?;
	choice_list
		.iter()
		.find(|&&(name, _)| name == wanted)
		.map(|&(_, choice)| choice)
		.ok_or_else(|| {
			let name_list: Vec<&str> = choice_list.iter().map(|&(name, _)| name).collect();
			let known = format!("one of: {list}", list = name_list.join(", "));
			entry
				.error(format!("unknown {key} '{wanted}'", key = entry.key))
				.with_help(
					suggestion(&wanted, &name_list)
						.map_or_else(|| known.clone(), |guess| format!("{guess} {known}")),
				)
		})
}

fn exclude_given(entry: &Entry<'_>) -> Result<ExcludeGiven, SettingError> {
	let mut found = ExcludeGiven::default();
	for (key, value) in section(entry, KeyPlace::ExcludeGiven)? {
		if key == "flag" {
			found.flag = value.text()?;
		} else {
			found.key = value.filled_string_list()?;
		}
	}
	Ok(found)
}

fn too_old(entry: &Entry<'_>) -> Result<TooOld, SettingError> {
	let mut found = TooOld::default();
	for (key, value) in section(entry, KeyPlace::TooOld)? {
		if key == "needs" {
			found.needs = value.text()?;
		} else {
			found.pattern = value.text()?;
		}
	}
	Ok(found)
}
