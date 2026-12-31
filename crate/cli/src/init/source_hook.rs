use setting::PathRegex;
use yaml::Yaml;

use super::yaml_key::{missing, value_of};

const ID_KEY: &str = "id";
const NO_PATTERN_LIST: [&str; 2] = ["", "^$"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LostHook {
	pub cause: String,
	pub id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SourceHook {
	pub argument_list: Option<Vec<String>>,
	pub dependency_list: Vec<String>,
	pub entry: Option<String>,
	pub exclude: Option<String>,
	pub excluded_type_list: Vec<String>,
	pub file: Option<String>,
	pub id: String,
	pub is_local: bool,
	pub language: Option<String>,
	pub pass_filenames: Option<bool>,
	pub stage_list: Vec<String>,
	pub type_list: Vec<String>,
	pub type_or_list: Vec<String>,
}

impl LostHook {
	pub(super) const fn of_file(cause: String) -> Self {
		Self { cause, id: None }
	}
}

impl SourceHook {
	fn named(id: &str, hook: &Yaml) -> Result<Self, String> {
		Ok(Self {
			argument_list: value_of(hook, "args")?,
			dependency_list: value_of(hook, "additional_dependencies")?.unwrap_or_default(),
			entry: value_of(hook, "entry")?,
			exclude: pattern_of(hook, "exclude")?,
			excluded_type_list: value_of(hook, "exclude_types")?.unwrap_or_default(),
			file: pattern_of(hook, "files")?,
			id: id.to_owned(),
			is_local: false,
			language: value_of(hook, "language")?,
			pass_filenames: value_of(hook, "pass_filenames")?,
			stage_list: value_of(hook, "stages")?.unwrap_or_default(),
			type_list: value_of(hook, "types")?.unwrap_or_default(),
			type_or_list: value_of(hook, "types_or")?.unwrap_or_default(),
		})
	}

	pub(super) fn read(hook: &Yaml) -> Result<Self, LostHook> {
		let id: String = value_of(hook, ID_KEY)
			.and_then(|found| found.ok_or_else(|| missing(hook, ID_KEY)))
			.map_err(LostHook::of_file)?;
		Self::named(&id, hook).map_err(|cause| LostHook {
			cause,
			id: Some(id),
		})
	}
}

pub(super) fn pattern_of(map: &Yaml, name: &str) -> Result<Option<String>, String> {
	let found: Option<String> = value_of(map, name)?;
	let Some(pattern) = found.filter(|pattern| !NO_PATTERN_LIST.contains(&pattern.as_str())) else {
		return Ok(None);
	};
	PathRegex::read(&pattern)
		.map(|_| Some(pattern))
		.map_err(|cause| {
			let line = map.get(name).map_or(map.line, |place| place.line);
			format!("line {line}: `{name}`: the regex {cause}")
		})
}
