use std::collections::BTreeMap;
use std::fs::{self, File, Permissions};
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::byte_text::ByteText;
use crate::git::Git;
use crate::tree_state::{FileKind, FileState, remove};
use crate::trouble::{Attempt, OnDisk as _};
use crate::visit::visited;

const EXECUTABLE_MODE: u32 = 0o755;
const PLAIN_MODE: u32 = 0o644;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Manner {
	InPlace,
	KeepTime,
	Rename,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct ModeSet {
	pub is_executable: bool,
	pub path: ByteText,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct NewContent {
	pub content: ByteText,
	pub is_executable: Option<bool>,
	pub manner: Manner,
	pub path: ByteText,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Change {
	Commit(String),
	Mode(ModeSet),
	Move { from: ByteText, to: ByteText },
	Remove(ByteText),
	Stage(Vec<ByteText>),
	Touch(ByteText),
	Visit(String),
	Write(NewContent),
}

impl Change {
	pub(crate) fn apply(&self, git: &Git<'_>) -> Attempt<()> {
		let base = git.place.repository();
		match self {
			Self::Commit(id) => {
				git.run(&["reset", "--hard", "--quiet", id])?;
				git.run(&["clean", "--force", "-d", "--quiet"])
			}
			Self::Mode(set) => mode_set(&base.join(set.path.path()), set.is_executable),
			Self::Move { from, to } => moved(&base.join(from.path()), &base.join(to.path())),
			Self::Remove(path) => remove(&base.join(path.path())),
			Self::Stage(path_list) => staged(git, path_list),
			Self::Touch(path) => timed(&base.join(path.path()), git.runner.now()),
			Self::Visit(id) => visited(git, id),
			Self::Write(new) => {
				let full = base.join(new.path.path());
				written(&full, &new.content.0, new.manner)?;
				new.is_executable
					.map_or(Ok(()), |wanted| mode_set(&full, wanted))
			}
		}
	}

	pub(crate) fn apply_to(&self, file_map: &mut BTreeMap<PathBuf, FileState>) {
		match self {
			Self::Commit(_) | Self::Stage(_) | Self::Touch(_) | Self::Visit(_) => {}
			Self::Mode(set) => {
				if let Some(state) = file_map.get_mut(&set.path.path()) {
					state.mode = mode_of(set.is_executable);
				}
			}
			Self::Move { from, to } => {
				if let Some(state) = file_map.remove(&from.path()) {
					drop(file_map.insert(to.path(), state));
				}
			}
			Self::Remove(path) => drop(file_map.remove(&path.path())),
			Self::Write(new) => {
				let path = new.path.path();
				let known = file_map.get(&path);
				let mode = new
					.is_executable
					.map_or_else(|| known.map_or(PLAIN_MODE, |state| state.mode), mode_of);
				let state = FileState {
					content: new.content.0.clone(),
					inode: known.map_or(0, |state| state.inode),
					kind: FileKind::File,
					mode,
					time: known.map_or(0, |state| state.time),
				};
				drop(file_map.insert(path, state));
			}
		}
	}

	pub(crate) fn path_list(&self) -> Vec<PathBuf> {
		match self {
			Self::Commit(_) | Self::Visit(_) => Vec::new(),
			Self::Mode(set) => vec![set.path.path()],
			Self::Remove(path) | Self::Touch(path) => vec![path.path()],
			Self::Write(new) => vec![new.path.path()],
			Self::Move { from, to } => vec![from.path(), to.path()],
			Self::Stage(path_list) => path_list.iter().map(ByteText::path).collect(),
		}
	}
}

const fn mode_of(is_executable: bool) -> u32 {
	if is_executable {
		EXECUTABLE_MODE
	} else {
		PLAIN_MODE
	}
}

fn mode_set(path: &Path, is_executable: bool) -> Attempt<()> {
	if path.symlink_metadata().is_err() {
		return Ok(());
	}
	fs::set_permissions(path, Permissions::from_mode(mode_of(is_executable)))
		.at("change the mode of", path)
}

fn moved(from: &Path, to: &Path) -> Attempt<()> {
	if from.symlink_metadata().is_err() {
		return Ok(());
	}
	parent_made(to)?;
	fs::rename(from, to).at("move", from)
}

fn parent_made(path: &Path) -> Attempt<()> {
	path.parent().map_or(Ok(()), |parent| {
		fs::create_dir_all(parent).at("make", parent)
	})
}

fn staged(git: &Git<'_>, path_list: &[ByteText]) -> Attempt<()> {
	let tracked = git.path_list(&["ls-files", "-z", "--cached"])?;
	let known_list: Vec<PathBuf> = path_list
		.iter()
		.map(ByteText::path)
		.filter(|path| {
			git.place.repository().join(path).symlink_metadata().is_ok() || tracked.contains(path)
		})
		.collect();
	git.on_path_list(&["add", "--all"], &known_list)
}

fn timed(path: &Path, time: SystemTime) -> Attempt<()> {
	if path.symlink_metadata().is_err() {
		return Ok(());
	}
	File::open(path)
		.and_then(|file| file.set_modified(time))
		.at("set the time of", path)
}

fn written(path: &Path, content: &[u8], manner: Manner) -> Attempt<()> {
	parent_made(path)?;
	let known = path.metadata().ok();
	match manner {
		Manner::InPlace => fs::write(path, content).at("write", path),
		Manner::KeepTime => {
			fs::write(path, content).at("write", path)?;
			known
				.and_then(|metadata| metadata.modified().ok())
				.map_or(Ok(()), |time| timed(path, time))
		}
		Manner::Rename => {
			let mut name = path.file_name().unwrap_or_default().to_owned();
			name.push(".draft~");
			let draft = path.with_file_name(name);
			File::create(&draft)
				.and_then(|mut file| file.write_all(content))
				.at("write", &draft)?;
			if let Some(metadata) = known {
				fs::set_permissions(&draft, metadata.permissions())
					.at("change the mode of", &draft)?;
			}
			fs::rename(&draft, path).at("move", &draft)
		}
	}
}

pub(crate) fn write(path: &Path, content: Vec<u8>, manner: Manner) -> Change {
	Change::Write(NewContent {
		content: ByteText(content),
		is_executable: None,
		manner,
		path: ByteText::of_path(path),
	})
}
