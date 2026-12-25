use serde::Deserialize;

use super::yaml_text::yaml_value;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct SourceHook {
	#[serde(rename = "args")]
	pub argument_list: Vec<String>,
	pub entry: Option<String>,
	pub exclude: Option<String>,
	#[serde(rename = "exclude_types")]
	pub excluded_type_list: Vec<String>,
	#[serde(rename = "files")]
	pub file: Option<String>,
	pub id: String,
	pub language: Option<String>,
	pub pass_filenames: Option<bool>,
	#[serde(rename = "stages")]
	pub stage_list: Vec<String>,
	#[serde(rename = "types")]
	pub type_list: Vec<String>,
	#[serde(rename = "types_or")]
	pub type_or_list: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SourceFile {
	pub exclude: Option<String>,
	pub file: Option<String>,
	pub hook_list: Vec<SourceHook>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawFile {
	#[serde(rename = "default_stages")]
	default_stage_list: Vec<String>,
	exclude: Option<String>,
	files: Option<String>,
	repos: Vec<RawRepository>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawRepository {
	#[serde(rename = "hooks")]
	hook_list: Vec<SourceHook>,
}

impl SourceFile {
	pub(crate) fn read(text: &str) -> Result<Self, String> {
		let raw: RawFile =
			serde_json::from_value(yaml_value(text)?).map_err(|error| error.to_string())?;
		let stage_list = raw.default_stage_list;
		Ok(Self {
			exclude: raw.exclude.filter(|pattern| holds_pattern(pattern)),
			file: raw.files.filter(|pattern| holds_pattern(pattern)),
			hook_list: raw
				.repos
				.into_iter()
				.flat_map(|repository| repository.hook_list)
				.map(|hook| SourceHook {
					exclude: hook.exclude.filter(|pattern| holds_pattern(pattern)),
					file: hook.file.filter(|pattern| holds_pattern(pattern)),
					stage_list: if hook.stage_list.is_empty() {
						stage_list.clone()
					} else {
						hook.stage_list
					},
					..hook
				})
				.collect(),
		})
	}
}

fn holds_pattern(pattern: &str) -> bool {
	!matches!(pattern, "" | "^$")
}
