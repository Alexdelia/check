use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::KeyEncoder;
use tree::{Entry, EntryKind};
use workspace::{is_in_store, own_path};

use crate::entry_text::entry_text;
use crate::part_draft::FORMAT_VERSION;
use crate::repo_path::inside;
use crate::submodule_text::submodule_text;
use crate::survey::Survey;

pub(crate) const ABSENT: &str = "absent";
const FOLDER_DOMAIN: &str = "check linked folder";
const LINK_LIMIT: usize = 16;
const LINK_SEPARATOR: &str = " -> ";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Reach {
	Listing,
	Place,
	Worktree,
}

#[derive(Debug, Default)]
pub(crate) struct ProjectValue {
	pub disk_path: Option<PathBuf>,
	pub folder: Option<PathBuf>,
	pub is_disk_only: bool,
	pub is_outside: bool,
	pub path_list: Vec<PathBuf>,
	pub text: String,
	pub unkeyed: Option<PathBuf>,
	pub wants_folder: bool,
}

enum Step {
	End(Option<String>),
	Inside(PathBuf),
}

impl ProjectValue {
	pub(crate) fn find(survey: &Survey<'_>, path: &Path, reach: Reach) -> io::Result<Option<Self>> {
		let mut value = Self::default();
		let mut current = path.to_path_buf();
		for _ in 0..LINK_LIMIT {
			match value.step(survey, &current, reach)? {
				Step::End(Some(text)) => {
					value.text.push_str(&text);
					return Ok(Some(value));
				}
				Step::End(None) if value.path_list.is_empty() => return Ok(None),
				Step::End(None) => {
					value.path_list.push(current);
					break;
				}
				Step::Inside(next) => current = next,
			}
		}
		value.text.push_str(ABSENT);
		Ok(Some(value))
	}

	fn follow(
		&mut self,
		survey: &Survey<'_>,
		(link, entry): (&Path, &Entry),
		rest: &Path,
	) -> io::Result<Step> {
		self.path_list.push(link.to_path_buf());
		self.text.push_str(&entry_text(entry));
		self.text.push_str(LINK_SEPARATOR);
		let start = Path::new(OsStr::from_bytes(survey.link_content(link)?));
		let target = if rest.as_os_str().is_empty() {
			self.wants_folder |= names_a_folder(start);
			start.to_path_buf()
		} else {
			start.join(rest)
		};
		let folder = link.parent().unwrap_or(link);
		if let Some(next) = inside(folder, &target).or_else(|| own_path_of(survey, folder, &target))
		{
			return Ok(Step::Inside(next));
		}
		if target.is_relative() {
			if !survey.view.is_disk {
				return Ok(Step::End(None));
			}
			self.is_disk_only = true;
		}
		self.outside(survey, &survey.view.place.join(folder).join(&target))
			.map(Step::End)
	}

	fn linked_folder(&mut self, survey: &Survey<'_>, folder: &Path) -> String {
		let mut encoder = KeyEncoder::new(FOLDER_DOMAIN, FORMAT_VERSION);
		for file in &survey.file_list {
			if file.path.starts_with(folder) {
				encoder.push_byte_list(file.path.as_os_str().as_bytes());
				encoder.push_text(&entry_text(file.entry));
				self.path_list.push(file.path.to_path_buf());
			}
		}
		self.folder = Some(folder.to_path_buf());
		format!("folder {key}", key = encoder.key())
	}

	fn on_disk(
		&mut self,
		survey: &Survey<'_>,
		path: &Path,
		reach: Reach,
	) -> io::Result<Option<String>> {
		let is_linked = !self.path_list.is_empty();
		let found = match reach {
			_ if self.wants_folder => None,
			Reach::Listing if is_linked => survey.worktree_value(path)?,
			Reach::Listing => None,
			Reach::Place => survey.disk_file.value(&survey.view.place.join(path))?,
			Reach::Worktree => survey.worktree_value(path)?,
		};
		if found.is_some() {
			self.is_disk_only |= reach == Reach::Place && !is_linked;
			self.is_outside = true;
			self.disk_path = Some(path.to_path_buf());
			return Ok(found);
		}
		if is_linked && survey.is_worktree() {
			return self.outside(survey, &survey.view.place.join(path));
		}
		Ok(None)
	}

	fn outside(&mut self, survey: &Survey<'_>, path: &Path) -> io::Result<Option<String>> {
		if !self.wants_folder
			&& let Some(text) = survey.disk_file.value(path)?
		{
			self.is_outside = !is_in_store(path);
			return Ok(Some(text));
		}
		let Some(folder) = survey.disk_file.folder(path)? else {
			return Ok(None);
		};
		self.is_outside = !is_in_store(path);
		if folder.is_over_limit {
			self.unkeyed = self.path_list.first().cloned();
		}
		Ok(Some(folder.text))
	}

	fn step(&mut self, survey: &Survey<'_>, path: &Path, reach: Reach) -> io::Result<Step> {
		let tree = &survey.view.listing.tree;
		if let Some(entry) = tree.get(path) {
			if entry.kind == EntryKind::Symlink {
				return self.follow(survey, (path, entry), Path::new(""));
			}
			if self.wants_folder && entry.kind.is_regular() {
				return Ok(Step::End(None));
			}
			self.path_list.push(path.to_path_buf());
			return Ok(Step::End(Some(entry_text(entry))));
		}
		let link = path.ancestors().skip(1).find_map(|folder| {
			tree.get(folder)
				.filter(|entry| entry.kind == EntryKind::Symlink)
				.map(|entry| (folder, entry))
		});
		if let Some((folder, entry)) = link {
			let rest = path.strip_prefix(folder).unwrap_or(path);
			return self.follow(survey, (folder, entry), rest);
		}
		if let Some(module) = tree.submodule_around(path) {
			if let Some(text) = submodule_text(survey, path) {
				self.path_list.push(module.to_path_buf());
				return Ok(Step::End(Some(text)));
			}
			self.is_disk_only = true;
		}
		if !self.path_list.is_empty() && survey.folder(path).is_some() {
			return Ok(Step::End(Some(self.linked_folder(survey, path))));
		}
		self.on_disk(survey, path, reach).map(Step::End)
	}
}

fn names_a_folder(target: &Path) -> bool {
	let text = target.as_os_str().as_bytes();
	text.ends_with(b"/") || text.ends_with(b"/.")
}

fn own_path_of(survey: &Survey<'_>, folder: &Path, target: &Path) -> Option<PathBuf> {
	let root = survey.view.worktree;
	own_path(root, &root.join(folder).join(target)).filter(|path| !path.as_os_str().is_empty())
}
