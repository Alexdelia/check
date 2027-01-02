use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use globset::GlobSet;

use crate::common_folder::common_folder;
use crate::glob_cache::GlobCache;
use crate::partial_exclude::split;
use crate::path_choice::PathChoice;
use crate::path_view::PathView;
use crate::script_head::may_be_script;
use crate::shebang::{interpreter, is_other_shell, names, names_other_shell, passed_on_list, stem};
use crate::shell_directive::directive_shell;
use crate::{LetterSet, PartialExclude, PathRegex, PatternSet};

const APPLET_SHELL: &str = "busybox";
const SHELL: &str = "sh";

#[derive(Clone, Debug, Default)]
pub struct FileRule {
	pub addition: Option<Box<Self>>,
	pub condition_list: Vec<PathRegex>,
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
	pub rewrites: bool,
	pub script_folder: Option<PatternSet>,
	pub setting_file_set: Arc<BTreeSet<PathBuf>>,
	pub shebang_list: Vec<String>,
	pub text: bool,
}

impl FileRule {
	fn chooses(&self, view: &PathView<'_>) -> bool {
		(self.includes(view) && !self.excludes(view) && self.meets_condition(view))
			|| self
				.addition
				.as_ref()
				.is_some_and(|addition| addition.chooses(view))
	}

	fn directive_selects(&self, head: &[u8]) -> bool {
		self.takes_directive()
			&& directive_shell(head)
				.is_some_and(|found| self.starts(found) || names(found, APPLET_SHELL))
	}

	fn excludes(&self, view: &PathView<'_>) -> bool {
		self.takes_away(view) || self.setting_file_set.contains(view.path())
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

	fn is_outside_script_folder(&self, path: &Path) -> bool {
		self.script_folder
			.as_ref()
			.is_some_and(|folder| !folder.matches(path))
	}

	fn is_unnamed_script(&self, path: &Path, executable: bool) -> bool {
		if self.shebang_list.is_empty() || !may_be_script(path, executable) {
			return false;
		}
		let view = PathView::new(path);
		!self.includes(&view)
			&& !self.excludes(&view)
			&& self.meets_condition(&view)
			&& !self.global_exclude.takes(&view)
	}

	#[must_use]
	pub fn is_unsure(&self, path: &Path) -> bool {
		let view = PathView::new(path);
		self.partial_exclude_list
			.iter()
			.chain([self.global_exclude.as_ref()])
			.any(|exclude| exclude.is_unsure(&view))
			|| self.condition_list.iter().any(|regex| regex.gave_up(path))
			|| self
				.addition
				.as_ref()
				.is_some_and(|addition| addition.is_unsure(path))
	}

	pub(crate) fn layered(
		cache: &GlobCache,
		include: &[String],
		exclude_list: &[&PathChoice],
		global_exclude: &Arc<PartialExclude>,
	) -> Result<Self, String> {
		let (mut taken, selected) = split(include)?;
		let mut plain_list = Vec::new();
		let mut partial_exclude_list = Vec::new();
		for &layer in exclude_list {
			if layer.is_plain() {
				taken.extend(split(&layer.glob_list)?.1);
				plain_list.extend(&layer.glob_list);
			} else {
				partial_exclude_list.push(PartialExclude::build(cache, layer)?);
			}
		}
		if global_exclude.is_plain() {
			plain_list.extend(&global_exclude.pattern_list);
		}
		let exclude = PatternSet::build(cache, &taken)?;
		let chosen = PatternSet::build(cache, &selected)?;
		Ok(Self {
			addition: None,
			condition_list: Vec::new(),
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
			rewrites: false,
			script_folder: None,
			setting_file_set: Arc::default(),
			shebang_list: Vec::new(),
			text: false,
		})
	}

	fn leads_to_script(&self, head: &[u8]) -> bool {
		let reads_shell = self.reads_shell();
		interpreter(head).is_some_and(|program| {
			self.resembles(program) || (reads_shell && is_other_shell(program))
		}) || passed_on_list(head).into_iter().any(|argument| {
			self.resembles(argument) || (reads_shell && names_other_shell(argument))
		})
	}

	#[must_use]
	pub fn leaves_out(&self, path: &Path) -> bool {
		let view = PathView::new(path);
		self.excludes(&view) || self.global_exclude.takes(&view)
	}

	#[must_use]
	pub fn leaves_script_out(&self, path: &Path, executable: bool) -> bool {
		self.is_unnamed_script(path, executable) && self.is_outside_script_folder(path)
	}

	fn meets_condition(&self, view: &PathView<'_>) -> bool {
		self.condition_list
			.iter()
			.all(|regex| regex.finds(view.path()) != Some(false))
	}

	#[must_use]
	pub fn needs_shebang(&self, path: &Path, executable: bool) -> bool {
		self.is_unnamed_script(path, executable) && !self.is_outside_script_folder(path)
	}

	pub fn new(include: &[String], exclude: &[String]) -> Result<Self, String> {
		Self::layered(
			&GlobCache::default(),
			include,
			&[&PathChoice::from(exclude.to_vec())],
			&Arc::default(),
		)
	}

	pub(crate) fn of_regex(regex: PathRegex) -> Self {
		Self {
			condition_list: vec![regex],
			..Self::new(&["**".to_owned()], &[]).unwrap_or_default()
		}
	}

	#[must_use]
	pub fn passes_on(&self, head: &[u8]) -> bool {
		!self.shebang_selects(head) && self.leads_to_script(head)
	}

	#[must_use]
	pub fn reads_shell(&self) -> bool {
		self.shebang_list.iter().any(|program| program == SHELL)
	}

	pub fn regex_iter(&self) -> impl Iterator<Item = &PathRegex> {
		self.partial_exclude_list
			.iter()
			.chain([self.global_exclude.as_ref()])
			.flat_map(|exclude| &exclude.regex_list)
			.chain(&self.condition_list)
	}

	fn resembles(&self, program: &[u8]) -> bool {
		self.shebang_list
			.iter()
			.any(|known| stem(known.as_bytes()) == stem(program))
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
	pub fn shebang_selects(&self, head: &[u8]) -> bool {
		interpreter(head).is_some_and(|found| self.starts(found)) || self.directive_selects(head)
	}

	fn starts(&self, interpreter: &[u8]) -> bool {
		self.shebang_list
			.iter()
			.any(|program| names(interpreter, program))
	}

	fn takes_away(&self, view: &PathView<'_>) -> bool {
		view.covered_by(&self.exclude, &self.exclude_directory, &self.exclude_letter)
			|| self
				.partial_exclude_list
				.iter()
				.any(|partial| partial.takes(view))
	}

	#[must_use]
	pub fn takes_directive(&self) -> bool {
		self.reads_shell() && !self.rewrites
	}
}
