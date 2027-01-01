use setting::PathRegex;
use yaml::Yaml;

use super::hook_pattern::pattern_of;
use super::known_hook::KnownHook;
use super::yaml_key::{missing, value_of};

const ID_KEY: &str = "id";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LostHook {
	pub cause: String,
	pub id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SourceHook {
	pub always_run: bool,
	pub argument_list: Option<Vec<String>>,
	pub dependency_list: Vec<String>,
	pub entry: Option<String>,
	pub exclude: Option<PathRegex>,
	pub excluded_type_list: Option<Vec<String>>,
	pub file: Option<PathRegex>,
	pub id: String,
	pub is_local: bool,
	pub language: Option<String>,
	pub pass_filenames: Option<bool>,
	pub revision: Option<String>,
	pub source: String,
	pub stage_list: Vec<String>,
	pub type_list: Option<Vec<String>>,
	pub type_or_list: Option<Vec<String>>,
}

impl LostHook {
	pub(super) const fn of_file(cause: String) -> Self {
		Self { cause, id: None }
	}
}

impl SourceHook {
	pub(super) fn manifest(&self) -> Option<KnownHook> {
		KnownHook::find(&self.id).filter(|_| !self.is_local || self.entry.is_none())
	}

	fn named(id: &str, hook: &Yaml) -> Result<Self, String> {
		Ok(Self {
			always_run: value_of(hook, "always_run")?.unwrap_or_default(),
			argument_list: value_of(hook, "args")?,
			dependency_list: value_of(hook, "additional_dependencies")?.unwrap_or_default(),
			entry: value_of(hook, "entry")?,
			exclude: pattern_of(hook, "exclude")?,
			excluded_type_list: value_of(hook, "exclude_types")?,
			file: pattern_of(hook, "files")?,
			id: id.to_owned(),
			is_local: false,
			language: value_of(hook, "language")?,
			pass_filenames: value_of(hook, "pass_filenames")?,
			revision: None,
			source: String::new(),
			stage_list: value_of(hook, "stages")?.unwrap_or_default(),
			type_list: value_of(hook, "types")?,
			type_or_list: value_of(hook, "types_or")?,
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

	pub(super) fn repository_name(&self) -> &str {
		self.source.trim_end_matches('/').trim_end_matches(".git")
	}
}
