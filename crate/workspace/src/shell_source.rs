use std::collections::BTreeSet;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::KeyEncoder;
use setting::{FileRule, ShellSetting};
use tree::{Entry, EntryKind, Tree};

use crate::View;
use crate::named_file::{add_named_file, is_nix};

pub(crate) const FLAKE_FILE_LIST: [&str; 2] = ["flake.nix", "flake.lock"];

const KEY_DOMAIN: &str = "shell";
const KEY_VERSION: u32 = 1;
const TOOLCHAIN_PREFIX: &[u8] = b"rust-toolchain";

pub(crate) fn shell_key(view: &View<'_>, setting: &ShellSetting) -> io::Result<String> {
	let listing = view.listing;
	let mut file_set = file_set(view, setting)?;
	file_set.retain(|path| !listing.untracked_set.contains(path));
	Ok(key(&listing.tree, setting, &file_set))
}

fn file_set(view: &View<'_>, setting: &ShellSetting) -> io::Result<BTreeSet<PathBuf>> {
	let chosen = given_rule(setting);
	let mut file_set: BTreeSet<PathBuf> = view
		.listing
		.tree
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
		add_named_file(view, &mut file_set)?;
	}
	Ok(file_set)
}

fn given_rule(setting: &ShellSetting) -> Option<FileRule> {
	if setting.input_list.is_empty() {
		return None;
	}
	FileRule::new(&setting.input_list, &[]).ok()
}

fn is_always_read(path: &Path) -> bool {
	FLAKE_FILE_LIST.iter().any(|name| path == Path::new(name))
		|| path
			.file_name()
			.is_some_and(|name| name.as_bytes().starts_with(TOOLCHAIN_PREFIX))
}

fn key(tree: &Tree, setting: &ShellSetting, file_set: &BTreeSet<PathBuf>) -> String {
	let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
	encoder.push_optional_text(setting.attribute.as_deref());
	encoder.push_count(file_set.len());
	for (path, entry) in file_set
		.iter()
		.filter_map(|path| Some((path, tree.get(path)?)))
	{
		encoder.push_byte_list(path.as_os_str().as_bytes());
		encoder.push_text(kind_name(entry));
		encoder.push_byte_list(entry.id.as_bytes());
	}
	encoder.key().to_string()
}

const fn kind_name(entry: &Entry) -> &'static str {
	match entry.kind {
		EntryKind::Executable => "executable",
		EntryKind::File => "file",
		EntryKind::Submodule => "submodule",
		EntryKind::Symlink => "symlink",
	}
}
