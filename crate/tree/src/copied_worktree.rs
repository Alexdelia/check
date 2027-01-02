use std::collections::BTreeMap;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::record::path_of;
use crate::{Git, GitError};

const ARGUMENT_LIST: [&str; 4] = ["worktree", "list", "--porcelain", "-z"];
const BARE: &[u8] = b"bare";
const BRANCH_START: &[u8] = b"branch ";
const COMMON_FILE: &str = "commondir";
const COMMON_TEXT: &[u8] = b"../..\n";
const FOLDER: &str = "worktrees";
const HEAD_FILE: &str = "HEAD";
const HEAD_START: &[u8] = b"HEAD ";
const NOWHERE: &str = "elsewhere/.git";
const PLACE_FILE: &str = "gitdir";
const ROOT_START: &[u8] = b"worktree ";
const SYMBOLIC_START: &[u8] = b"ref: ";

type FileMap = BTreeMap<PathBuf, Vec<u8>>;

#[derive(Debug, Default)]
struct OtherWorktree {
	head: Option<Vec<u8>>,
	is_bare: bool,
	root: PathBuf,
}

impl OtherWorktree {
	fn of(field_list: &[&[u8]]) -> Self {
		field_list.iter().fold(Self::default(), |known, field| {
			if let Some(root) = field.strip_prefix(ROOT_START) {
				Self {
					root: path_of(root),
					..known
				}
			} else if let Some(branch) = field.strip_prefix(BRANCH_START) {
				Self {
					head: Some([SYMBOLIC_START, branch, b"\n"].concat()),
					..known
				}
			} else if let Some(commit) = field.strip_prefix(HEAD_START) {
				Self {
					head: Some([commit, b"\n"].concat()),
					..known
				}
			} else {
				Self {
					is_bare: known.is_bare || *field == BARE,
					..known
				}
			}
		})
	}
}

pub(crate) fn worktree_map(git: &Git<'_>, directory: &Path) -> Result<FileMap, GitError> {
	let mut file_map = FileMap::new();
	if !has_linked_worktree(git) {
		return Ok(file_map);
	}
	let listed = git.call(&ARGUMENT_LIST)?;
	let field_list: Vec<&[u8]> = listed.stdout.split(|byte| *byte == 0).collect();
	let head_iter = field_list
		.split(|field| field.is_empty())
		.filter(|record| !record.is_empty())
		.map(OtherWorktree::of)
		.filter(|known| !known.is_bare && Some(known.root.as_path()) != git.root())
		.filter_map(|known| known.head);
	for (number, head) in head_iter.enumerate() {
		let name = Path::new(FOLDER).join(number.to_string());
		let place = directory.join(&name).join(NOWHERE);
		drop(file_map.insert(
			name.join(PLACE_FILE),
			[place.as_os_str().as_bytes(), b"\n"].concat(),
		));
		drop(file_map.insert(name.join(COMMON_FILE), COMMON_TEXT.to_vec()));
		drop(file_map.insert(name.join(HEAD_FILE), head));
	}
	Ok(file_map)
}

fn has_linked_worktree(git: &Git<'_>) -> bool {
	fs::read_dir(git.common_dir().join(FOLDER)).is_ok_and(|mut found| found.next().is_some())
}
