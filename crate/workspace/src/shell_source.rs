use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

use once::KeyEncoder;
use setting::{FileRule, ShellSetting};
use tree::{Entry, EntryKind, Tree};

use crate::View;
use crate::nix_literal::nix_literal_list;
use crate::project_path::project_path;

const FLAKE_FILE_LIST: [&str; 2] = ["flake.lock", "flake.nix"];
const KEY_DOMAIN: &str = "shell";
const KEY_VERSION: u32 = 1;
const TOOLCHAIN_PREFIX: &[u8] = b"rust-toolchain";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShellSource {
	pub key: String,
	pub untracked_list: Vec<PathBuf>,
}

impl ShellSource {
	pub(crate) fn of(view: &View<'_>, setting: &ShellSetting) -> io::Result<Self> {
		let listing = view.listing;
		let (untracked_list, seen_list): (Vec<_>, Vec<_>) = file_set(view, setting)?
			.into_iter()
			.partition(|path| listing.untracked_set.contains(path));
		Ok(Self {
			key: key(&listing.tree, setting, &seen_list),
			untracked_list,
		})
	}
}

fn file_set(view: &View<'_>, setting: &ShellSetting) -> io::Result<BTreeSet<PathBuf>> {
	let tree = &view.listing.tree;
	let chosen = given_rule(setting);
	let mut file_set: BTreeSet<PathBuf> = tree
		.iter()
		.map(|located| located.0)
		.filter(|path| {
			is_always_read(path)
				|| chosen
					.as_ref()
					.map_or_else(|| is_nix(path), |rule| rule.selects(path))
		})
		.map(Path::to_path_buf)
		.collect();
	if chosen.is_none() {
		add_named(view, &mut file_set)?;
	}
	Ok(file_set)
}

fn add_named(view: &View<'_>, file_set: &mut BTreeSet<PathBuf>) -> io::Result<()> {
	let tree = &view.listing.tree;
	let mut folder_set = BTreeSet::new();
	let mut reader_list: Vec<PathBuf> = file_set
		.iter()
		.filter(|path| is_nix(path) || is_symlink(tree, path))
		.cloned()
		.collect();
	while !reader_list.is_empty() {
		let mut link_list = Vec::new();
		for path in named_list(view, &reader_list)? {
			if !tree.contains(&path) {
				drop(folder_set.insert(path));
			} else if file_set.insert(path.clone()) && is_symlink(tree, &path) {
				link_list.push(path);
			}
		}
		reader_list = link_list;
	}
	file_set.extend(
		tree.iter()
			.map(|located| located.0)
			.filter(|path| {
				path.ancestors()
					.skip(1)
					.any(|folder| folder_set.contains(folder))
			})
			.map(Path::to_path_buf),
	);
	Ok(())
}

fn given_rule(setting: &ShellSetting) -> Option<FileRule> {
	Some(&setting.input_list)
		.filter(|input_list| !input_list.is_empty())
		.and_then(|input_list| FileRule::new(input_list, &[]).ok())
}

fn is_always_read(path: &Path) -> bool {
	FLAKE_FILE_LIST.iter().any(|name| path == Path::new(name))
		|| path
			.file_name()
			.is_some_and(|name| name.as_bytes().starts_with(TOOLCHAIN_PREFIX))
}

fn is_nix(path: &Path) -> bool {
	path.extension() == Some(OsStr::new("nix"))
}

fn is_symlink(tree: &Tree, path: &Path) -> bool {
	tree.get(path)
		.is_some_and(|entry| entry.kind == EntryKind::Symlink)
}

const fn kind_name(entry: &Entry) -> &'static str {
	match entry.kind {
		EntryKind::Executable => "executable",
		EntryKind::File => "file",
		EntryKind::Submodule => "submodule",
		EntryKind::Symlink => "symlink",
	}
}

fn key(tree: &Tree, setting: &ShellSetting, path_list: &[PathBuf]) -> String {
	let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
	encoder.push_optional_text(setting.attribute.as_deref());
	encoder.push_count(path_list.len());
	for (path, entry) in path_list
		.iter()
		.filter_map(|path| Some((path, tree.get(path)?)))
	{
		encoder.push_byte_list(path.as_os_str().as_bytes());
		encoder.push_text(kind_name(entry));
		encoder.push_byte_list(entry.id.as_bytes());
	}
	encoder.key().to_string()
}

fn named_list(view: &View<'_>, reader_list: &[PathBuf]) -> io::Result<BTreeSet<PathBuf>> {
	let path_list: Vec<&Path> = reader_list.iter().map(PathBuf::as_path).collect();
	let mut named_set = BTreeSet::new();
	for (path, content) in path_list.iter().zip(view.read_list(&path_list)) {
		let folder = path.parent().unwrap_or(path);
		let text = content?.unwrap_or_default();
		let literal_list = if is_symlink(&view.listing.tree, path) {
			vec![PathBuf::from(OsString::from_vec(text))]
		} else {
			nix_literal_list(&text)
		};
		named_set.extend(
			literal_list
				.iter()
				.filter_map(|literal| project_path(folder, literal))
				.filter(|named| !named.as_os_str().is_empty()),
		);
	}
	Ok(named_set)
}
