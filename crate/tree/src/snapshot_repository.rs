use std::collections::BTreeMap;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::both;

use crate::copied_config::copied_config;
use crate::copied_reference::{CopiedHead, reference_map};
use crate::copied_state::state_map;
use crate::copied_worktree::worktree_map;
use crate::exact_folder::ExactFolder;
use crate::removal::removed;
use crate::{Git, GitError, ObjectId};

const ALTERNATE_FILE: &str = "objects/info/alternates";
const CONFIG_FILE: &str = "config";
const FOLDER_LIST: [&str; 5] = [
	"objects",
	"objects/pack",
	"refs",
	"refs/heads",
	"refs/tags",
];
const HEAD_FILE: &str = "HEAD";
const INDEX_FILE: &str = "index";
const OBJECT_FOLDER: &str = "objects";

#[derive(Debug)]
pub(crate) struct SnapshotRepository<'capture> {
	commit: Option<ObjectId>,
	directory: PathBuf,
	source: Git<'capture>,
}

impl<'capture> SnapshotRepository<'capture> {
	fn file_map(&self) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitError> {
		let source = &self.source;
		let ((head, reference), config) = both(
			|| {
				both(
					|| CopiedHead::of(source, self.commit.as_ref()),
					|| reference_map(source),
				)
			},
			|| copied_config(source),
		);
		let known_head = head?;
		let mut file_map = GitError::at(source.git_dir(), |_| {
			state_map(source, known_head.is_own)
		})?;
		file_map.extend(reference?);
		file_map.extend(worktree_map(source, &self.directory)?);
		file_map.extend([
			(
				PathBuf::from(ALTERNATE_FILE),
				alternate_line(&source.common_dir().join(OBJECT_FOLDER)),
			),
			(PathBuf::from(CONFIG_FILE), config?),
			(PathBuf::from(HEAD_FILE), known_head.text),
		]);
		Ok(file_map)
	}

	pub(crate) fn hold(&self, index: &Path) -> Result<(), GitError> {
		let folder = ExactFolder::new(self.file_map()?, &FOLDER_LIST);
		GitError::at(&self.directory, |directory| {
			folder.hold(directory, Path::new(INDEX_FILE))
		})?;
		GitError::at(&self.directory.join(INDEX_FILE), |copy| {
			removed(copy)?;
			fs::copy(index, copy).map(drop)
		})
	}

	pub(crate) fn new(source: &Git<'capture>, root: &Path, commit: Option<ObjectId>) -> Self {
		Self {
			commit,
			directory: root.join(".git"),
			source: source.clone(),
		}
	}
}

fn alternate_line(folder: &Path) -> Vec<u8> {
	let raw = folder.as_os_str().as_bytes();
	if !raw.contains(&b'\n') {
		return [raw, b"\n"].concat();
	}
	let mut quoted = vec![b'"'];
	for byte in raw {
		match *byte {
			b'\n' => quoted.extend_from_slice(b"\\n"),
			b'"' | b'\\' => quoted.extend_from_slice(&[b'\\', *byte]),
			ordinary => quoted.push(ordinary),
		}
	}
	quoted.extend_from_slice(b"\"\n");
	quoted
}
