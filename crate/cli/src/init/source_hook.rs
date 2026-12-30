use serde::Deserialize;
use serde_json::Value;

use super::yaml_text::{LostText, read_yaml};

const ID_KEY: &str = "id:";
const ID_WALL_LIST: [char; 6] = [' ', '\t', '\n', ',', '{', '}'];
const EMPTY_CAUSE: &str = "it holds no `repos`";
const LOCAL: &str = "local";
const NOT_TEXT_CAUSE: &str = "it cannot be read as UTF-8";
const QUOTE_LIST: [char; 2] = ['"', '\''];
const REPOSITORY_KEY: &str = "repos";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LostHook {
	pub cause: String,
	pub id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct SourceHook {
	#[serde(rename = "args")]
	pub argument_list: Option<Vec<String>>,
	#[serde(rename = "additional_dependencies")]
	pub dependency_list: Vec<String>,
	pub entry: Option<String>,
	pub exclude: Option<String>,
	#[serde(rename = "exclude_types")]
	pub excluded_type_list: Vec<String>,
	#[serde(rename = "files")]
	pub file: Option<String>,
	pub id: String,
	#[serde(skip)]
	pub is_local: bool,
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
	pub lost_list: Vec<LostHook>,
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
	hook_list: Vec<Value>,
	repo: Option<String>,
}

impl SourceFile {
	pub(crate) const fn holds_nothing(&self) -> bool {
		self.hook_list.is_empty() && self.lost_list.is_empty()
	}

	pub(crate) fn read(text: &str) -> Self {
		let reading = read_yaml(text);
		let mut found = Self {
			lost_list: reading.lost_list.iter().flat_map(lost_hook_list).collect(),
			..Self::default()
		};
		if found.lost_list.is_empty() && reading.value.get(REPOSITORY_KEY).is_none() {
			found.lost_list.push(LostHook {
				cause: EMPTY_CAUSE.to_owned(),
				id: None,
			});
		}
		let whole = Option::<RawFile>::deserialize(reading.value).unwrap_or_else(|error| {
			found.lost_list.push(LostHook {
				cause: error.to_string(),
				id: None,
			});
			None
		});
		let Some(raw) = whole else {
			return found;
		};
		found.exclude = raw.exclude.filter(|pattern| holds_pattern(pattern));
		found.file = raw.files.filter(|pattern| holds_pattern(pattern));
		for repository in raw.repos {
			let is_local = repository.repo.as_deref() == Some(LOCAL);
			for value in repository.hook_list {
				match hook_of(value) {
					Ok(hook) => found.hook_list.push(SourceHook {
						is_local,
						stage_list: if hook.stage_list.is_empty() {
							raw.default_stage_list.clone()
						} else {
							hook.stage_list
						},
						..hook
					}),
					Err(lost) => found.lost_list.push(lost),
				}
			}
		}
		found
	}

	pub(crate) fn unreadable() -> Self {
		Self {
			lost_list: vec![LostHook {
				cause: NOT_TEXT_CAUSE.to_owned(),
				id: None,
			}],
			..Self::default()
		}
	}
}

fn holds_pattern(pattern: &str) -> bool {
	!matches!(pattern, "" | "^$")
}

fn hook_of(value: Value) -> Result<SourceHook, LostHook> {
	let id = value.get("id").and_then(Value::as_str).map(str::to_owned);
	let lost = |cause: String| LostHook {
		cause,
		id: id.clone(),
	};
	if id.is_none() {
		return Err(lost("a hook holds no `id`".to_owned()));
	}
	SourceHook::deserialize(value)
		.map(|hook| SourceHook {
			exclude: hook.exclude.filter(|pattern| holds_pattern(pattern)),
			file: hook.file.filter(|pattern| holds_pattern(pattern)),
			..hook
		})
		.map_err(|error| lost(error.to_string()))
}

fn lost_hook_list(lost: &LostText) -> Vec<LostHook> {
	let mut found: Vec<LostHook> = lost
		.text
		.lines()
		.filter(|line| !line.trim_start().starts_with('#'))
		.flat_map(|line| {
			line.match_indices(ID_KEY)
				.filter(|&(index, _)| {
					let before = line.get(..index).unwrap_or_default();
					before.is_empty() || before.ends_with(ID_WALL_LIST)
				})
				.filter_map(|(index, _)| line.get(index.saturating_add(ID_KEY.len())..))
		})
		.filter_map(|rest| {
			let word = rest.trim_start().split(ID_WALL_LIST).next()?;
			let id = word.trim_matches(QUOTE_LIST);
			(!id.is_empty()).then(|| LostHook {
				cause: lost.cause.clone(),
				id: Some(id.to_owned()),
			})
		})
		.collect();
	if found.is_empty() {
		found.push(LostHook {
			cause: lost.cause.clone(),
			id: None,
		});
	}
	found
}
