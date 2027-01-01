use std::path::{Path, PathBuf};

use app::Exit;
use setting::PathRegex;
use ui::prose;
use yaml::{Yaml, YamlError, document_list};

use super::hook_pattern::pattern_of;
use super::repository_view::RepositoryView;
use super::source_hook::{LostHook, SourceHook};
use super::yaml_key::{list_of, value_of};
use crate::failure::{Failure, Place};

const EMPTY_CAUSE: &str = "it holds no `repos`";
const LOCAL: &str = "local";
const NOT_TEXT_CAUSE: &str = "it cannot be read as UTF-8";
const REPOSITORY_KEY: &str = "repos";
const SECOND_CAUSE: &str = "a second document starts here, hooks stand in 1";
pub(super) const SOURCE_NAME: &str = ".pre-commit-config.yaml";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SourceFile {
	pub exclude: Option<PathRegex>,
	pub file: Option<PathRegex>,
	pub hook_list: Vec<SourceHook>,
	pub is_bare_list: bool,
	pub lost_list: Vec<LostHook>,
}

impl SourceFile {
	pub(crate) fn found(view: &RepositoryView) -> Result<Option<Self>, Failure> {
		let path = Path::new(SOURCE_NAME);
		if !view.holds(path) {
			return Ok(None);
		}
		let text = view
			.text(path)
			.ok_or_else(|| refused(None, None, NOT_TEXT_CAUSE))?;
		Self::read(&text)
			.map(Some)
			.map_err(|error| refused(Some(error.line), Some(error.column), error.message))
	}

	pub(crate) const fn holds_nothing(&self) -> bool {
		self.hook_list.is_empty() && self.lost_list.is_empty()
	}

	fn kept<Found>(&mut self, result: Result<Found, String>) -> Option<Found> {
		result
			.map_err(|cause| self.lost_list.push(LostHook::of_file(cause)))
			.ok()
	}

	fn read(text: &str) -> Result<Self, YamlError> {
		let document_list = document_list(text)?;
		if let Some(second) = document_list.get(1) {
			return Err(YamlError {
				column: 1,
				line: second.line,
				message: SECOND_CAUSE.to_owned(),
			});
		}
		let mut found = Self::default();
		match document_list.first() {
			Some(whole) if whole.list().is_some() || whole.get(REPOSITORY_KEY).is_some() => {
				found.take(whole);
			}
			_ => found
				.lost_list
				.push(LostHook::of_file(EMPTY_CAUSE.to_owned())),
		}
		Ok(found)
	}

	fn take(&mut self, whole: &Yaml) {
		self.exclude = self.kept(pattern_of(whole, "exclude")).flatten();
		self.file = self.kept(pattern_of(whole, "files")).flatten();
		self.is_bare_list = whole.list().is_some();
		let default_stage_list: Vec<String> = self
			.kept(value_of(whole, "default_stages"))
			.flatten()
			.unwrap_or_default();
		let repository_list = whole
			.list()
			.map_or_else(|| list_of(whole, REPOSITORY_KEY), Ok);
		for repository in self.kept(repository_list).unwrap_or_default() {
			let origin = repository.get("repo").and_then(Yaml::text);
			let revision = repository.get("rev").and_then(Yaml::text);
			for hook in self.kept(list_of(repository, "hooks")).unwrap_or_default() {
				match SourceHook::read(hook) {
					Ok(read) => self.hook_list.push(SourceHook {
						is_local: origin == Some(LOCAL),
						revision: revision.map(str::to_owned),
						source: origin.unwrap_or_default().to_owned(),
						stage_list: if read.stage_list.is_empty() {
							default_stage_list.clone()
						} else {
							read.stage_list
						},
						..read
					}),
					Err(lost) => self.lost_list.push(lost),
				}
			}
		}
	}
}

fn refused(line: Option<u32>, column: Option<u32>, cause: impl Into<String>) -> Failure {
	Failure {
		place: Some(Place {
			column,
			line,
			path: PathBuf::from(SOURCE_NAME),
		}),
		..Failure::new(Exit::Config, cause).with_help(prose!(
			"repair it, or move it away: init then writes what fits the files"
		))
	}
}
