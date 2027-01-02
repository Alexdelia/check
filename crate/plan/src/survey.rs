use std::collections::HashMap;
use std::io;
use std::ops::Range;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::OnceLock;

use setting::{FileRule, PartialExclude};
use tree::{Content, Entry, EntryKind, Git};
use workspace::View;

use crate::config_name_index::ConfigNameIndex;
use crate::disk_file::DiskFile;
use crate::linked_value::{LinkText, LinkedValue, link_text};
use crate::selection_memory::{Chosen, SelectionMemory};

const AFTER_FOLDER_SEPARATOR: u8 = b'0';
const FIRST_LINE_LIMIT: usize = 4096;
const FOLDER_SEPARATOR: u8 = b'/';

#[derive(Debug)]
pub(crate) struct Survey<'view> {
	pub disk_file: DiskFile,
	pub exclude: &'view PartialExclude,
	pub file_list: Vec<SurveyedFile<'view>>,
	pub first_line_map: OnceLock<HashMap<usize, Option<Vec<u8>>>>,
	pub folder_list: Vec<Folder<'view>>,
	pub folder_map: HashMap<&'view Path, usize>,
	pub history: OnceLock<io::Result<String>>,
	pub kept_list: OnceLock<Vec<bool>>,
	pub link_text: OnceLock<LinkText>,
	pub linked_value: OnceLock<io::Result<LinkedValue>>,
	pub name_index: OnceLock<ConfigNameIndex>,
	pub selection: Option<SelectionMemory>,
	pub view: View<'view>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SurveyedFile<'view> {
	pub entry: &'view Entry,
	pub folder: usize,
	pub path: &'view Path,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UnitEntry {
	Every,
	Regular,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Folder<'view> {
	pub parent: Option<usize>,
	pub path: &'view Path,
}

impl<'view> Survey<'view> {
	fn add_folder(&mut self, path: &'view Path) -> usize {
		if let Some(known) = self.folder_map.get(path) {
			return *known;
		}
		let parent = path.parent().map(|parent| self.add_folder(parent));
		let position = self.folder_list.len();
		self.folder_list.push(Folder { parent, path });
		let _: Option<usize> = self.folder_map.insert(path, position);
		position
	}

	pub(crate) fn content_list(&self, file_list: &[(&Path, &Entry)]) -> Vec<io::Result<Vec<u8>>> {
		let view = self.view;
		Content::new(view.git, Some((view.place, &view.listing.tree))).read_list(file_list)
	}

	fn first_line_map(&self) -> &HashMap<usize, Option<Vec<u8>>> {
		self.first_line_map.get_or_init(|| {
			let (position_list, script_list): (Vec<usize>, Vec<(&Path, &Entry)>) = self
				.file_list
				.iter()
				.enumerate()
				.filter(|&(_, file)| {
					file.entry.kind == EntryKind::Executable && file.path.extension().is_none()
				})
				.map(|(position, file)| (position, (file.path, file.entry)))
				.unzip();
			position_list
				.into_iter()
				.zip(self.content_list(&script_list))
				.map(|(position, content)| (position, content.ok().map(first_line)))
				.collect()
		})
	}

	pub(crate) fn folder(&self, path: &Path) -> Option<usize> {
		self.folder_map.get(path).copied()
	}

	pub(crate) fn history(&self, git: &Git<'_>) -> io::Result<String> {
		self.history
			.get_or_init(|| {
				git.history_id()
					.map(|id| id.to_string())
					.map_err(io::Error::other)
			})
			.as_ref()
			.cloned()
			.map_err(again)
	}

	pub(crate) fn input_list(&self, rule: &FileRule) -> Vec<usize> {
		self.remembered(Chosen::Input, rule, || {
			self.inside(rule)
				.filter(|&(position, file)| self.selects(rule, position, file))
				.map(|(position, _)| position)
				.collect()
		})
	}

	pub(crate) fn inside(
		&self,
		rule: &FileRule,
	) -> impl Iterator<Item = (usize, &SurveyedFile<'view>)> {
		let range = rule
			.folder()
			.map_or(0..self.file_list.len(), |folder| self.range(folder));
		self.file_list
			.iter()
			.enumerate()
			.skip(range.start)
			.take(range.len())
	}

	pub(crate) fn is_any_kept(&self, rule: &FileRule) -> bool {
		!self
			.remembered(Chosen::First, rule, || {
				self.inside(rule)
					.find(|(_, file)| rule.selects_kept(file.path))
					.map(|(position, _)| position)
					.into_iter()
					.collect()
			})
			.is_empty()
	}

	fn is_kept(&self, position: usize) -> bool {
		self.kept_list
			.get_or_init(|| {
				self.file_list
					.iter()
					.map(|file| !self.exclude.excludes(file.path))
					.collect()
			})
			.get(position)
			.is_some_and(|kept| *kept)
	}

	pub(crate) fn is_worktree(&self) -> bool {
		self.view.is_disk && self.view.place == self.view.worktree
	}

	pub(crate) fn keep_selection(&self) {
		let is_sound = self
			.first_line_map
			.get()
			.is_none_or(|line_map| line_map.values().all(Option::is_some));
		if let Some(memory) = self.selection.as_ref().filter(|_| is_sound) {
			memory.keep();
		}
	}

	pub(crate) fn link_content(&self, link: &Path) -> io::Result<&[u8]> {
		match self.link_text.get_or_init(|| link_text(self)).get(link) {
			Some(Ok(content)) => Ok(content),
			Some(Err(error)) => Err(again(error)),
			None => Ok(&[]),
		}
	}

	pub(crate) fn linked_value(&self) -> io::Result<&LinkedValue> {
		self.linked_value
			.get_or_init(|| LinkedValue::of(self))
			.as_ref()
			.map_err(again)
	}

	pub(crate) fn name_index(&self) -> &ConfigNameIndex {
		self.name_index.get_or_init(|| ConfigNameIndex::of(self))
	}

	pub(crate) fn new(view: View<'view>, exclude: &'view PartialExclude) -> Self {
		let mut survey = Self {
			disk_file: DiskFile::default(),
			exclude,
			file_list: Vec::with_capacity(view.listing.tree.len()),
			first_line_map: OnceLock::new(),
			folder_list: Vec::new(),
			folder_map: HashMap::new(),
			history: OnceLock::new(),
			kept_list: OnceLock::new(),
			link_text: OnceLock::new(),
			linked_value: OnceLock::new(),
			name_index: OnceLock::new(),
			selection: None,
			view,
		};
		let mut parent = Path::new("");
		let mut folder = survey.add_folder(parent);
		for (path, entry) in view.listing.tree.iter() {
			let next = path.parent().unwrap_or_else(|| Path::new(""));
			if next.as_os_str() != parent.as_os_str() {
				parent = next;
				folder = survey.add_folder(parent);
			}
			survey.file_list.push(SurveyedFile {
				entry,
				folder,
				path,
			});
		}
		survey
	}

	pub(crate) fn position(&self, path: &Path) -> Option<usize> {
		self.file_list
			.binary_search_by(|file| file.path.as_os_str().cmp(path.as_os_str()))
			.ok()
	}

	fn range(&self, folder: &Path) -> Range<usize> {
		let place_of = |end: u8| {
			let limit = [folder.as_os_str().as_bytes(), &[end]].concat();
			self.file_list
				.partition_point(|file| file.path.as_os_str().as_bytes() < limit.as_slice())
		};
		place_of(FOLDER_SEPARATOR)..place_of(AFTER_FOLDER_SEPARATOR)
	}

	fn remembered(
		&self,
		chosen: Chosen<'_>,
		rule: &FileRule,
		selected: impl FnOnce() -> Vec<usize>,
	) -> Vec<usize> {
		match &self.selection {
			Some(memory) => memory.position_list(chosen, rule, selected),
			None => selected(),
		}
	}

	fn selects(&self, rule: &FileRule, position: usize, file: &SurveyedFile<'_>) -> bool {
		rule.selects_kept(file.path)
			|| (rule.needs_shebang(file.path, file.entry.kind == EntryKind::Executable)
				&& self.first_line_map().get(&position).is_none_or(|line| {
					line.as_deref()
						.is_none_or(|text| rule.shebang_selects(text))
				}))
	}

	pub(crate) fn unit_file_list(&self, rule: &FileRule, entry: UnitEntry) -> Vec<usize> {
		self.remembered(Chosen::Unit(self.exclude, entry), rule, || {
			self.inside(rule)
				.filter(|&(position, file)| {
					(entry == UnitEntry::Every || file.entry.kind.is_regular())
						&& self.is_kept(position)
						&& self.selects(rule, position, file)
				})
				.map(|(position, _)| position)
				.collect()
		})
	}

	pub(crate) fn with_memory(self, folder: &Path) -> Self {
		Self {
			selection: Some(SelectionMemory::of(folder, &self.file_list)),
			..self
		}
	}

	pub(crate) fn worktree_value(&self, path: &Path) -> io::Result<Option<String>> {
		let found = self.disk_file.value(&self.view.worktree.join(path))?;
		let is_shown = found.is_some()
			&& (self.is_worktree() || self.view.read(path).is_ok_and(|content| content.is_some()));
		Ok(found.filter(|_| is_shown))
	}
}

fn again(error: &io::Error) -> io::Error {
	io::Error::new(error.kind(), error.to_string())
}

fn first_line(mut content: Vec<u8>) -> Vec<u8> {
	let end = content
		.iter()
		.take(FIRST_LINE_LIMIT)
		.position(|byte| *byte == b'\n')
		.unwrap_or(FIRST_LINE_LIMIT);
	content.truncate(end);
	content
}
