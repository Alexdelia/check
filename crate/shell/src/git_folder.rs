use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

const COMMON_FILE: &str = "commondir";
const FOLDER_KEYWORD: &[u8] = b"gitdir: ";
const GIT: &str = ".git";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GitFolder {
	pub common: PathBuf,
	pub own: PathBuf,
}

impl GitFolder {
	pub(crate) fn is_linked(&self) -> bool {
		self.common != self.own
	}

	pub(crate) fn of(root: &Path) -> Self {
		let entry = root.join(GIT);
		let own = fs::read(&entry)
			.ok()
			.and_then(|text| Some(folder_in(root, text.strip_prefix(FOLDER_KEYWORD)?)))
			.unwrap_or(entry);
		match fs::read(own.join(COMMON_FILE)) {
			Ok(text) => Self {
				common: folder_in(&own, &text),
				own,
			},
			Err(_) => Self::plain(own),
		}
	}

	pub(crate) fn plain(own: PathBuf) -> Self {
		Self {
			common: own.clone(),
			own,
		}
	}
}

pub(crate) fn is_git(root: &Path) -> bool {
	root.join(GIT).exists()
}

pub(crate) fn is_relative_git(value: &OsStr) -> bool {
	Path::new(value).starts_with(GIT)
}

fn folder_in(base: &Path, text: &[u8]) -> PathBuf {
	let line = text.split(|byte| *byte == b'\n').next().unwrap_or_default();
	let folder = base.join(OsStr::from_bytes(line));
	fs::canonicalize(&folder).unwrap_or(folder)
}
