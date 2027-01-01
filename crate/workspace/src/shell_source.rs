use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::KeyEncoder;
use setting::{FILE_NAME, FileRule, ProgramChoice, ShellSetting};
use shell::ShellOrigin;
use tree::{Entry, EntryKind, Tree};

use crate::View;
use crate::definition_file::is_definition;
use crate::mentioned_file::add_mentioned_file;
use crate::named_file::{add_named_file, is_nix};
use crate::project_path::project_path;
use crate::project_reader::setting_text;
use crate::shell_origin::FLAKE_FILE;

pub(crate) const FLAKE_FILE_LIST: [&str; 2] = [FLAKE_FILE, "flake.lock"];

const KEY_DOMAIN: &str = "shell";
const KEY_VERSION: u32 = 3;
const TOOLCHAIN_PREFIX: &[u8] = b"rust-toolchain";

pub(crate) fn shell_key(
	view: &View<'_>,
	setting: &ShellSetting,
	origin: ShellOrigin<'_>,
	given_list: &[(OsString, OsString)],
) -> io::Result<String> {
	let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
	push_origin(&mut encoder, origin);
	encoder.push_count(given_list.len());
	for (name, value) in given_list {
		encoder.push_byte_list(name.as_bytes());
		encoder.push_byte_list(value.as_bytes());
	}
	let mut file_set = file_set(view, setting, origin)?;
	if matches!(origin, ShellOrigin::Flake(_)) {
		file_set.retain(|path| !view.listing.untracked_set.contains(path));
	}
	push_file_set(&mut encoder, &view.listing.tree, &file_set);
	if file_set.iter().any(|path| is_nix(path)) {
		push_program_choice(&mut encoder, view, origin)?;
	}
	Ok(encoder.key().to_string())
}

fn file_set(
	view: &View<'_>,
	setting: &ShellSetting,
	origin: ShellOrigin<'_>,
) -> io::Result<BTreeSet<PathBuf>> {
	if let ShellOrigin::Command(word_list) = origin {
		return command_file_set(view, word_list);
	}
	let chosen = given_rule(setting).filter(|_| matches!(origin, ShellOrigin::Flake(_)));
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

pub(crate) fn command_file_set(
	view: &View<'_>,
	word_list: &[String],
) -> io::Result<BTreeSet<PathBuf>> {
	let mut file_set: BTreeSet<PathBuf> = view
		.listing
		.tree
		.iter()
		.map(|located| located.0)
		.filter(|path| is_definition(word_list, path))
		.map(Path::to_path_buf)
		.collect();
	add_mentioned_file(view, word_list, &mut file_set)?;
	add_named_file(view, &mut file_set)?;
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

fn push_file_set(encoder: &mut KeyEncoder, tree: &Tree, file_set: &BTreeSet<PathBuf>) {
	encoder.push_count(file_set.len());
	for (path, entry) in file_set
		.iter()
		.filter_map(|path| Some((path, tree.get(path)?)))
	{
		encoder.push_byte_list(path.as_os_str().as_bytes());
		encoder.push_text(kind_name(entry));
		encoder.push_byte_list(entry.id.as_bytes());
	}
}

fn push_origin(encoder: &mut KeyEncoder, origin: ShellOrigin<'_>) {
	match origin {
		ShellOrigin::Command(word_list) => {
			encoder.push_text("command");
			encoder.push_count(word_list.len());
			for word in word_list {
				encoder.push_text(word);
			}
		}
		ShellOrigin::Flake(attribute) => {
			encoder.push_text("flake");
			encoder.push_optional_text(attribute);
		}
		ShellOrigin::NixFile(attribute, file) => {
			encoder.push_text("file");
			encoder.push_optional_text(attribute);
			encoder.push_byte_list(file.as_os_str().as_bytes());
		}
	}
}

fn push_program_choice(
	encoder: &mut KeyEncoder,
	view: &View<'_>,
	origin: ShellOrigin<'_>,
) -> io::Result<()> {
	let text = |path: &Path| {
		let is_unseen =
			matches!(origin, ShellOrigin::Flake(_)) && view.listing.untracked_set.contains(path);
		let is_there = view.listing.tree.contains(path) && !is_unseen;
		if is_there {
			setting_text(view, path)
		} else {
			Ok(None)
		}
	};
	let main = ProgramChoice::read(&text(Path::new(FILE_NAME))?.unwrap_or_default());
	encoder.push_text(&main.text);
	for path in main
		.extend_list
		.iter()
		.filter_map(|name| project_path(Path::new(""), Path::new(name)))
	{
		let extended = text(&path)?.map(|known| ProgramChoice::read(&known).text);
		encoder.push_optional_text(extended.as_deref());
	}
	Ok(())
}

const fn kind_name(entry: &Entry) -> &'static str {
	match entry.kind {
		EntryKind::Executable => "executable",
		EntryKind::File => "file",
		EntryKind::Submodule => "submodule",
		EntryKind::Symlink => "symlink",
	}
}
