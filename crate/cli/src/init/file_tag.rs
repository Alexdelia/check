use std::iter::once;
use std::path::{Path, PathBuf};

use setting::FileRule;

use super::repository_view::RepositoryView;
use super::tag_extension::EXTENSION_LIST;
use super::tag_name::{INTERPRETER_LIST, NAME_LIST};

const EVERY_TAG_LIST: [&str; 2] = ["file", "text"];
const GLOB_SIGN_LIST: [char; 9] = ['!', '*', ',', '?', '[', '\\', ']', '{', '}'];
const OWN_EXTENSION_LIST: [(&str, &str); 2] = [("dockerfile", "dockerfile"), ("sh", "sh")];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnknownTag(pub String);

struct FileTag {
	extension_list: Vec<&'static str>,
	name_list: Vec<&'static str>,
}

impl FileTag {
	fn find(tag: &str) -> Option<Self> {
		let found = Self {
			extension_list: word_list(&EXTENSION_LIST, tag)
				.chain(word_list(&OWN_EXTENSION_LIST, tag))
				.collect(),
			name_list: word_list(&NAME_LIST, tag).collect(),
		};
		(!found.extension_list.is_empty() || !found.name_list.is_empty()).then_some(found)
	}

	fn glob_list(&self, view: &RepositoryView) -> Vec<String> {
		let mut glob_list: Vec<String> = self
			.extension_list
			.iter()
			.map(|extension| format!("*.{extension}"))
			.collect();
		for name in &self.name_list {
			glob_list.push((*name).to_owned());
			if !name.contains('.') {
				if !self.is_start_of_other(name) {
					glob_list.push(format!("{name}.*"));
				}
				glob_list.push(format!("*.{name}"));
			}
		}
		let usual = FileRule::new(&glob_list, &[]).unwrap_or_default();
		glob_list.extend(
			view.path_list
				.iter()
				.filter(|path| !usual.selects(path))
				.filter_map(|path| self.glob_of(path)),
		);
		glob_list
	}

	fn glob_of(&self, path: &Path) -> Option<String> {
		let extension = path.extension().and_then(|found| found.to_str());
		if let Some(odd) = extension.filter(|found| {
			let usual = found.to_lowercase();
			self.extension_list.contains(&usual.as_str())
		}) {
			return Some(format!("*.{odd}"));
		}
		let name = path.file_name()?.to_str()?;
		once(name)
			.chain(name.split('.'))
			.find(|part| known_name_iter().any(|known| known == *part))
			.filter(|part| self.name_list.contains(part))
			.map(|_| escaped(name))
	}

	fn is_start_of_other(&self, name: &str) -> bool {
		known_name_iter()
			.filter(|known| !self.name_list.contains(known))
			.any(|known| {
				known
					.strip_prefix(name)
					.is_some_and(|rest| rest.starts_with('.'))
			})
	}
}

pub(crate) fn script_list(
	tag_list: &[String],
	exclude_list: &[String],
	view: &RepositoryView,
) -> Vec<PathBuf> {
	let program_list: Vec<String> = tag_list
		.iter()
		.flat_map(|tag| word_list(&INTERPRETER_LIST, tag))
		.map(str::to_owned)
		.collect();
	let include_list = tag_glob_list(&[], tag_list, view).unwrap_or_default();
	let Ok(mut rule) = FileRule::new(&include_list, exclude_list) else {
		return Vec::new();
	};
	rule.shebang_list = program_list;
	view.path_list
		.iter()
		.filter(|path| rule.needs_shebang(path, view.is_executable(path)))
		.filter(|path| {
			view.script_head(path)
				.is_some_and(|head| rule.shebang_selects(&head))
		})
		.cloned()
		.collect()
}

pub(crate) fn tag_glob_list(
	every_list: &[String],
	either_list: &[String],
	view: &RepositoryView,
) -> Result<Vec<String>, UnknownTag> {
	let mut narrowed: Vec<String> = Vec::new();
	let takes_every = either_list.iter().any(|tag| is_every(tag));
	for tag in either_list.iter().filter(|_| !takes_every) {
		narrowed.extend(globs(tag, view)?);
	}
	for tag in every_list {
		if is_every(tag) {
			continue;
		}
		let glob_list = globs(tag, view)?;
		if !narrowed.is_empty() {
			return Err(UnknownTag(tag.clone()));
		}
		narrowed.extend(glob_list);
	}
	narrowed.sort_unstable();
	narrowed.dedup();
	Ok(narrowed)
}

fn escaped(name: &str) -> String {
	name.chars()
		.flat_map(|letter| {
			GLOB_SIGN_LIST
				.contains(&letter)
				.then_some('\\')
				.into_iter()
				.chain([letter])
		})
		.collect()
}

fn globs(tag: &str, view: &RepositoryView) -> Result<Vec<String>, UnknownTag> {
	FileTag::find(tag)
		.map(|found| found.glob_list(view))
		.ok_or_else(|| UnknownTag(tag.to_owned()))
}

pub(super) fn has_tag(glob: &str) -> bool {
	glob.strip_prefix("*.").is_none_or(|extension| {
		EXTENSION_LIST
			.iter()
			.chain(&OWN_EXTENSION_LIST)
			.any(|(_, text)| text.split(' ').any(|known| known == extension))
	})
}

pub(super) fn is_every(tag: &str) -> bool {
	EVERY_TAG_LIST.contains(&tag)
}

fn known_name_iter() -> impl Iterator<Item = &'static str> {
	NAME_LIST.iter().flat_map(|&(_, text)| text.split(' '))
}

fn word_list(table: &'static [(&str, &str)], tag: &str) -> impl Iterator<Item = &'static str> {
	table
		.iter()
		.filter(move |&&(known, _)| known == tag)
		.flat_map(|&(_, text)| text.split(' '))
}
