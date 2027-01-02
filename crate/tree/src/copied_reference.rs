use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use crate::record::{path_of, split_once};
use crate::{Git, GitError, ObjectId};

const HEAD: &str = "HEAD";
const PACKED: &str = "packed-refs";
const PACKED_START: &[u8] = b"# pack-refs with: sorted \n";
const REFTABLE_STUB: &[u8] = b"ref: refs/heads/.invalid";
const SYMBOLIC_START: &[u8] = b"ref: ";

pub(crate) struct CopiedHead {
	pub is_own: bool,
	pub text: Vec<u8>,
}

impl CopiedHead {
	pub(crate) fn of(git: &Git<'_>, commit: Option<&ObjectId>) -> Result<Self, GitError> {
		if let Some(wanted) = commit
			&& git.head()?.as_ref() != Some(wanted)
		{
			return Ok(Self {
				is_own: false,
				text: line(wanted),
			});
		}
		Ok(Self {
			is_own: true,
			text: own_head(git)?,
		})
	}
}

fn is_plain(name: &Path) -> bool {
	name.components()
		.all(|component| matches!(component, Component::Normal(_)))
}

fn line(commit: &ObjectId) -> Vec<u8> {
	format!("{commit}\n").into_bytes()
}

fn own_head(git: &Git<'_>) -> Result<Vec<u8>, GitError> {
	let path = git.git_dir().join(HEAD);
	if !path.is_symlink() {
		match fs::read(&path) {
			Ok(text) if !text.starts_with(REFTABLE_STUB) => return Ok(text),
			Err(error) if error.kind() != ErrorKind::NotFound => {
				return Err(GitError::file(&path, error));
			}
			Err(_) | Ok(_) => {}
		}
	}
	let symbolic = git.answer(&git.steady_call(&["symbolic-ref", "--quiet", HEAD]))?;
	if let Some(captured) = symbolic {
		return Ok([SYMBOLIC_START, captured.stdout.trim_ascii_end(), b"\n"].concat());
	}
	git.head()?
		.as_ref()
		.map(line)
		.ok_or_else(|| GitError::file(&path, ErrorKind::NotFound.into()))
}

pub(crate) fn reference_map(git: &Git<'_>) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitError> {
	let call = git.steady_call(&[
		"for-each-ref",
		"--format=%(objectname) %(refname) %(symref)",
	]);
	let captured = git.passed(&call)?;
	let mut packed = PACKED_START.to_vec();
	let mut file_map = BTreeMap::new();
	for found in captured.stdout.split(|byte| *byte == b'\n') {
		if found.is_empty() {
			continue;
		}
		let (id, rest) = split_once(found, b' ').ok_or_else(|| GitError::output(&call))?;
		let (name, target) = split_once(rest, b' ').ok_or_else(|| GitError::output(&call))?;
		if target.is_empty() {
			packed.extend([id, b" ", name, b"\n"].concat());
			continue;
		}
		let path = path_of(name);
		if !is_plain(&path) {
			return Err(GitError::output(&call));
		}
		drop(file_map.insert(path, [SYMBOLIC_START, target, b"\n"].concat()));
	}
	drop(file_map.insert(PathBuf::from(PACKED), packed));
	Ok(file_map)
}
