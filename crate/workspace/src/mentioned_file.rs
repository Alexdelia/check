use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use setting::taskless_text;
use tree::{EntryKind, Tree};

use crate::View;
use crate::definition_file::is_requirement;
use crate::project_path::project_path;

const LOCK_SUFFIX: &str = ".lock";
const MANIFEST: &str = "pyproject.toml";
const SCRIPT_KIND_LIST: [&str; 2] = ["bash", "sh"];
const SEPARATOR_LIST: &[u8] = b"\"'`;(){}[]=,:&|<>#*\\";
const SOURCING_FOLDER_LIST: [&str; 4] = [".config/mise", ".flox", ".mise", "mise"];
const SOURCING_PREFIX_LIST: [&str; 6] = [".env", ".mise", "devbox.", "devenv.", "mise.", "pixi."];

pub(crate) fn add_mentioned_file(
	view: &View<'_>,
	word_list: &[String],
	file_set: &mut BTreeSet<PathBuf>,
) -> io::Result<()> {
	let tree = &view.listing.tree;
	let odd_list: Vec<&Path> = tree
		.iter()
		.map(|located| located.0)
		.filter(|path| {
			path.as_os_str()
				.as_bytes()
				.iter()
				.any(|byte| is_separator(*byte))
		})
		.collect();
	let mut unread_list: Vec<PathBuf> = file_set
		.iter()
		.filter(|path| can_source(word_list, path))
		.cloned()
		.collect();
	while !unread_list.is_empty() {
		let path_list: Vec<&Path> = unread_list.iter().map(PathBuf::as_path).collect();
		let mut found_set = BTreeSet::new();
		for (path, content) in path_list.iter().zip(view.read_list(&path_list)) {
			let text = String::from_utf8_lossy(&content?.unwrap_or_default()).into_owned();
			found_set.extend(mentioned_set(view, path, &text, &odd_list));
		}
		unread_list = found_set
			.into_iter()
			.filter(|path| file_set.insert(path.clone()) && is_script(path))
			.collect();
	}
	Ok(())
}

fn can_source(word_list: &[String], path: &Path) -> bool {
	let name = path.file_name().unwrap_or_default().to_string_lossy();
	let is_known = name == MANIFEST
		|| is_requirement(&name)
		|| SOURCING_PREFIX_LIST
			.iter()
			.any(|prefix| name.starts_with(prefix))
		|| SOURCING_FOLDER_LIST
			.iter()
			.any(|folder| path.starts_with(folder))
		|| is_word(word_list, path);
	is_known && !name.ends_with(LOCK_SUFFIX)
}

fn is_file(tree: &Tree, path: &Path) -> bool {
	tree.get(path)
		.is_some_and(|entry| entry.kind != EntryKind::Submodule)
}

fn is_script(path: &Path) -> bool {
	path.extension()
		.is_none_or(|kind| SCRIPT_KIND_LIST.iter().any(|known| kind == *known))
}

fn is_separator(byte: u8) -> bool {
	byte.is_ascii_whitespace() || SEPARATOR_LIST.contains(&byte)
}

pub(crate) fn is_word(word_list: &[String], path: &Path) -> bool {
	word_list
		.iter()
		.any(|word| path == Path::new(word.trim_start_matches("./")))
}

fn mentioned_set(
	view: &View<'_>,
	path: &Path,
	text: &str,
	odd_list: &[&Path],
) -> BTreeSet<PathBuf> {
	let tree = &view.listing.tree;
	let beside = path.parent().unwrap_or(path);
	let is_toml = path.extension().is_some_and(|kind| kind == "toml");
	let read = if is_toml {
		taskless_text(text)
	} else {
		text.to_owned()
	};
	let odd = odd_list
		.iter()
		.filter(|known| read.contains(&*known.to_string_lossy()))
		.map(|known| known.to_path_buf());
	read.as_bytes()
		.split(|byte| is_separator(*byte))
		.filter(|word| !word.is_empty())
		.flat_map(|word| name_list(view.worktree, word))
		.flat_map(|name| [Path::new(""), beside].map(|folder| project_path(folder, name)))
		.flatten()
		.filter(|found| is_file(tree, found))
		.chain(odd)
		.filter(|found| path.file_name() != Some(OsStr::new(MANIFEST)) || is_sourced_kind(found))
		.collect()
}

fn is_sourced_kind(path: &Path) -> bool {
	path.extension()
		.is_some_and(|kind| SCRIPT_KIND_LIST.iter().any(|known| kind == *known))
}

fn name_list<'word>(root: &Path, word: &'word [u8]) -> Vec<&'word Path> {
	let path = Path::new(OsStr::from_bytes(word));
	let is_below = word.starts_with(b"$") || (word.starts_with(b"/") && !word.starts_with(b"//"));
	let below_a_variable = path
		.components()
		.next()
		.filter(|_| is_below)
		.and_then(|first| path.strip_prefix(first).ok());
	[Some(path), below_a_variable, path.strip_prefix(root).ok()]
		.into_iter()
		.flatten()
		.collect()
}
