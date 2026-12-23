use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::{Entry, EntryKind};

use crate::entry_text::entry_text;
use crate::repo_path::inside;
use crate::survey::Survey;

const ABSENT: &str = "absent";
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
	pub path_list: Vec<PathBuf>,
	pub text: String,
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
				Step::End(None) => break,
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
		let content = survey
			.content_list(&[(link, entry)])
			.pop()
			.unwrap_or_else(|| Ok(Vec::new()))?;
		let target = Path::new(OsStr::from_bytes(&content)).join(rest);
		let folder = link.parent().unwrap_or(link);
		match inside(folder, &target) {
			Some(next) => Ok(Step::Inside(next)),
			None => survey
				.disk_file
				.value(&survey.view.place.join(folder).join(target))
				.map(Step::End),
		}
	}

	fn on_disk(
		&mut self,
		survey: &Survey<'_>,
		path: &Path,
		reach: Reach,
	) -> io::Result<Option<String>> {
		let is_linked = !self.path_list.is_empty();
		let root = match reach {
			Reach::Worktree => survey.view.worktree,
			Reach::Place => survey.view.place,
			Reach::Listing if is_linked && survey.view.is_disk => survey.view.place,
			Reach::Listing => return Ok(None),
		};
		let found = survey.disk_file.value(&root.join(path))?;
		if found.is_some() {
			self.disk_path = Some(path.to_path_buf());
		}
		Ok(found)
	}

	fn step(&mut self, survey: &Survey<'_>, path: &Path, reach: Reach) -> io::Result<Step> {
		let tree = &survey.view.listing.tree;
		if let Some(entry) = tree.get(path) {
			if entry.kind == EntryKind::Symlink {
				return self.follow(survey, (path, entry), Path::new(""));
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
		self.on_disk(survey, path, reach).map(Step::End)
	}
}
