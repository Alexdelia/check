use std::borrow::Cow;
use std::cell::RefCell;
use std::path::Path;

use crate::GuessRequest;
use crate::byte_text;
use crate::clean_path::clean_path;
use crate::guess::folder_trail::{FolderMove, FolderTrail, folder_move};
use crate::path_index::{PathIndex, break_count};
use crate::project_file::ProjectFile;
use crate::uri::file_path;

const DART_SOURCE: &str = "lib/";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Known<'run> {
	pub is_sure: bool,
	pub path: &'run str,
}

pub(crate) struct Resolver<'run> {
	folder: String,
	here: RefCell<Vec<String>>,
	names_part: bool,
	project_file: &'run ProjectFile,
	root: String,
	trail: FolderTrail,
}

impl<'run> Known<'run> {
	const fn sure(path: &'run str) -> Self {
		Self {
			is_sure: true,
			path,
		}
	}
}

impl<'run> Resolver<'run> {
	fn base(&self, text: &str) -> Option<&'run str> {
		self.below(&self.folder, text)
			.or_else(|| self.below(&self.root, text))
	}

	fn below(&self, folder: &str, text: &str) -> Option<&'run str> {
		if text.starts_with("../") {
			let whole = format!("{folder}/{text}");
			return self.index().exact(self.below_root(&cleaned(&whole))?);
		}
		let relative = self.below_root(folder)?;
		if relative.is_empty() {
			return self.index().exact(&cleaned(text));
		}
		self.index().exact(&cleaned(&format!("{relative}/{text}")))
	}

	fn below_root<'text>(&self, path: &'text str) -> Option<&'text str> {
		if self.root == "/" {
			return path.strip_prefix('/');
		}
		let rest = path.strip_prefix(self.root.as_str())?;
		if rest.is_empty() {
			Some(rest)
		} else {
			rest.strip_prefix('/')
		}
	}

	pub(crate) fn break_limit(&self) -> usize {
		self.index()
			.break_limit()
			.saturating_add(break_count(&self.root))
	}

	pub(crate) fn exact(&self, text: &str) -> Option<Known<'run>> {
		if text.starts_with('/') {
			let path = self.index().exact(self.below_root(&cleaned(text))?)?;
			return Some(Known::sure(path));
		}
		if let Some(here) = self.here.borrow().last()
			&& let Some(path) = self.below(here, text)
		{
			return Some(Known::sure(path));
		}
		self.relative(text)
	}

	pub(crate) fn follow(&self, line: &str) -> bool {
		match folder_move(line) {
			Some((_, FolderMove::Entered(folder))) => {
				self.here.borrow_mut().push(folder.to_owned());
				true
			}
			Some((_, FolderMove::Left)) => {
				drop(self.here.borrow_mut().pop());
				true
			}
			None => false,
		}
	}

	fn index(&self) -> &'run PathIndex {
		self.project_file.index()
	}

	pub(crate) fn is_last_word(&self, word: &str) -> bool {
		self.index().is_last_word(word)
	}

	pub(crate) fn new(request: GuessRequest<'run>, trail: FolderTrail) -> Self {
		let resolver = Self {
			folder: byte_text::of_path(&clean_path(request.folder)),
			here: RefCell::default(),
			names_part: false,
			project_file: request.project_file,
			root: byte_text::of_path(&clean_path(request.root)),
			trail,
		};
		let names_part = resolver
			.part_iter()
			.any(|part| resolver.trail.points_into(part));
		Self {
			names_part,
			..resolver
		}
	}

	pub(crate) fn package_file(&self, text: &str) -> Option<Known<'run>> {
		let (_, inside) = text.split_once('/')?;
		let source = format!("{DART_SOURCE}{inside}");
		self.exact(&source).or_else(|| self.unique_end(&source))
	}

	fn part_iter(&self) -> impl Iterator<Item = &str> {
		self.trail
			.folder_iter()
			.filter_map(|folder| self.below_root(folder))
			.filter(|part| !part.is_empty())
	}

	pub(crate) fn path(&self, text: &str) -> Option<Known<'run>> {
		file_path(text).map_or_else(
			|| self.exact(text).or_else(|| self.unique_end(text)),
			|path| self.exact(&byte_text::of_path(&path)),
		)
	}

	fn relative(&self, text: &str) -> Option<Known<'run>> {
		let base = self.base(text);
		let told_list = self.told_list(text, base);
		let is_built_elsewhere = self.trail.has_built()
			&& !self.trail.builds(&self.folder)
			&& !self.trail.builds(&self.root);
		match (base, told_list.as_slice()) {
			(None, [one]) => Some(Known::sure(one)),
			(Some(path), _) if is_built_elsewhere && self.names_part => Some(Known::sure(path)),
			(Some(_), [one]) if is_built_elsewhere => Some(Known {
				is_sure: false,
				path: one,
			}),
			(path, _) => path.map(|known| Known {
				is_sure: false,
				path: known,
			}),
		}
	}

	pub(crate) fn stand_at_level_of(&self, line: &str) -> bool {
		self.trail
			.of_level(line)
			.map(|folder| self.here.borrow_mut().push(folder.to_owned()))
			.is_some()
	}

	pub(crate) fn start(&self) {
		self.here.borrow_mut().clear();
	}

	pub(crate) fn step_back(&self) {
		drop(self.here.borrow_mut().pop());
	}

	fn told_list(&self, text: &str, base: Option<&str>) -> Vec<&'run str> {
		let mut told_list: Vec<&'run str> = self
			.trail
			.folder_iter()
			.filter_map(|folder| self.below(folder, text))
			.filter(|path| Some(*path) != base)
			.collect();
		told_list.sort_unstable();
		told_list.dedup();
		told_list
	}

	pub(crate) fn twin_list(&self, path: &str) -> Vec<&'run str> {
		if let Some(twin) = self.twin_of_part(path) {
			return vec![twin];
		}
		let folder = self
			.below_root(&self.folder)
			.filter(|folder| !folder.is_empty())
			.map_or_else(String::new, |folder| format!("{folder}/"));
		let text = path.strip_prefix(folder.as_str()).unwrap_or(path);
		let told_list = self.told_list(text, Some(path));
		if !told_list.is_empty() {
			return told_list;
		}
		self.index()
			.end_iter(text)
			.filter(|other| *other != path && other.starts_with(&folder))
			.collect()
	}

	fn twin_of_part(&self, path: &str) -> Option<&'run str> {
		let inside = self
			.part_iter()
			.find_map(|part| path.strip_prefix(part)?.strip_prefix('/'))?;
		self.base(inside).filter(|base| *base != path)
	}

	pub(crate) fn unique_end(&self, text: &str) -> Option<Known<'run>> {
		let end = text.trim_start_matches("./");
		if end.is_empty() || end.starts_with('/') || end.starts_with("../") {
			return None;
		}
		let mut found = self.index().end_iter(end);
		let first = found.next()?;
		found.next().is_none().then_some(Known::sure(first))
	}
}

fn cleaned(path: &str) -> Cow<'_, str> {
	let is_clean = !path.starts_with("./")
		&& !path.contains("//")
		&& !path.contains("/./")
		&& !path.contains("../");
	if is_clean {
		return Cow::Borrowed(path);
	}
	Cow::Owned(byte_text::of_path(&clean_path(Path::new(path))))
}
