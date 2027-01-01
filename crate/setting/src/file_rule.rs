use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use globset::GlobSet;

use crate::common_folder::common_folder;
use crate::glob_cache::GlobCache;
use crate::partial_exclude::{gives_back, split};
use crate::path_view::PathView;
use crate::shebang::{interpreter, names};
use crate::{LetterSet, PartialExclude, PatternSet};

#[derive(Clone, Debug, Default)]
pub struct FileRule {
	pub addition: Option<Box<Self>>,
	pub exclude: GlobSet,
	pub exclude_directory: GlobSet,
	pub exclude_letter: LetterSet,
	pub folder: Option<PathBuf>,
	pub global_exclude: Arc<PartialExclude>,
	pub include: GlobSet,
	pub include_directory: GlobSet,
	pub include_letter: LetterSet,
	pub partial_exclude_list: Vec<PartialExclude>,
	pub path_set: Option<Arc<BTreeSet<PathBuf>>>,
	pub pattern_list: Vec<String>,
	pub setting_file_set: Arc<BTreeSet<PathBuf>>,
	pub shebang_list: Vec<String>,
	pub text: bool,
}

impl FileRule {
	fn chooses(&self, view: &PathView<'_>) -> bool {
		(self.includes(view) && !self.excludes(view))
			|| self
				.addition
				.as_ref()
				.is_some_and(|addition| addition.chooses(view))
	}

	fn excludes(&self, view: &PathView<'_>) -> bool {
		view.covered_by(&self.exclude, &self.exclude_directory, &self.exclude_letter)
			|| self
				.partial_exclude_list
				.iter()
				.any(|partial| partial.takes(view))
			|| self.setting_file_set.contains(view.path())
	}

	#[must_use]
	pub fn folder(&self) -> Option<&Path> {
		if self.addition.is_some() || self.path_set.is_some() || !self.shebang_list.is_empty() {
			return None;
		}
		self.folder.as_deref()
	}

	fn includes(&self, view: &PathView<'_>) -> bool {
		self.path_set.as_ref().map_or_else(
			|| view.covered_by(&self.include, &self.include_directory, &self.include_letter),
			|path_set| path_set.contains(view.path()),
		)
	}

	pub(crate) fn layered(
		cache: &GlobCache,
		include: &[String],
		exclude_list: &[&[String]],
		global_exclude: &Arc<PartialExclude>,
	) -> Result<Self, String> {
		let (mut taken, selected) = split(include)?;
		let mut plain_list = Vec::new();
		let mut partial_exclude_list = Vec::new();
		for &layer in exclude_list {
			if gives_back(layer) {
				partial_exclude_list.push(PartialExclude::build(cache, layer)?);
			} else {
				taken.extend(split(layer)?.1);
				plain_list.extend(layer);
			}
		}
		if !global_exclude.gives_back() {
			plain_list.extend(&global_exclude.pattern_list);
		}
		let exclude = PatternSet::build(cache, &taken)?;
		let chosen = PatternSet::build(cache, &selected)?;
		Ok(Self {
			addition: None,
			exclude: exclude.path,
			exclude_directory: exclude.directory,
			exclude_letter: exclude.letter,
			folder: common_folder(include),
			global_exclude: Arc::clone(global_exclude),
			include: chosen.path,
			include_directory: chosen.directory,
			include_letter: chosen.letter,
			partial_exclude_list,
			path_set: None,
			pattern_list: include
				.iter()
				.cloned()
				.chain(plain_list.into_iter().map(|text| format!("!{text}")))
				.collect(),
			setting_file_set: Arc::default(),
			shebang_list: Vec::new(),
			text: false,
		})
	}

	#[must_use]
	pub fn needs_shebang(&self, path: &Path, executable: bool) -> bool {
		if !executable || self.shebang_list.is_empty() || path.extension().is_some() {
			return false;
		}
		let view = PathView::new(path);
		!self.includes(&view) && !self.excludes(&view) && !self.global_exclude.takes(&view)
	}

	pub fn new(include: &[String], exclude: &[String]) -> Result<Self, String> {
		Self::layered(&GlobCache::default(), include, &[exclude], &Arc::default())
	}

	#[must_use]
	pub fn selects(&self, path: &Path) -> bool {
		let view = PathView::new(path);
		self.chooses(&view) && !self.global_exclude.takes(&view)
	}

	#[must_use]
	pub fn selects_kept(&self, path: &Path) -> bool {
		self.chooses(&PathView::new(path))
	}

	#[must_use]
	pub fn shebang_selects(&self, first_line: &[u8]) -> bool {
		interpreter(first_line).is_some_and(|found| {
			self.shebang_list
				.iter()
				.any(|program| names(found, program))
		})
	}
}
