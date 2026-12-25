use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use lockfile::LockFile;

use crate::draft_name::{is_draft_name, is_held_name};
use crate::draft_page::{draft_list, record_text};
use crate::{DraftPage, Tree};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DraftLedger {
	folder: PathBuf,
}

struct Sweep<'sweep> {
	known: OnceCell<Option<Tree>>,
	root: &'sweep Path,
	tracked: &'sweep dyn Fn() -> Option<Tree>,
}

impl DraftLedger {
	#[must_use]
	pub fn listed_set(&self) -> BTreeSet<PathBuf> {
		self.page_list()
			.iter()
			.flat_map(|page| draft_list(page))
			.collect()
	}

	#[must_use]
	pub fn living_set(&self) -> BTreeSet<PathBuf> {
		self.page_list()
			.iter()
			.filter(|page| LockFile::is_held(page).unwrap_or(false))
			.flat_map(|page| draft_list(page))
			.collect()
	}

	#[must_use]
	pub const fn new(folder: PathBuf) -> Self {
		Self { folder }
	}

	pub fn page(&self) -> io::Result<DraftPage> {
		DraftPage::new(&self.folder)
	}

	fn page_list(&self) -> Vec<PathBuf> {
		fs::read_dir(&self.folder)
			.into_iter()
			.flatten()
			.flatten()
			.map(|entry| entry.path())
			.collect()
	}

	pub fn sweep(&self, root: &Path, tracked: &dyn Fn() -> Option<Tree>) {
		let sweep = Sweep {
			known: OnceCell::new(),
			root,
			tracked,
		};
		for page in self.page_list() {
			let _: Option<()> = sweep.page(&page).ok();
		}
	}
}

impl Sweep<'_> {
	fn is_settled(&self, draft: &Path) -> bool {
		let Ok(metadata) = fs::symlink_metadata(draft) else {
			return true;
		};
		let Ok(path) = draft.strip_prefix(self.root) else {
			return false;
		};
		if is_in_nested_repository(draft, self.root) {
			return false;
		}
		let Some(tree) = self.known.get_or_init(self.tracked) else {
			return false;
		};
		tree.contains(path) || !is_removable(draft, &metadata) || fs::remove_file(draft).is_ok()
	}

	fn page(&self, page: &Path) -> io::Result<()> {
		let Some(lock) = LockFile::try_exclusive(page)? else {
			return Ok(());
		};
		let listed = draft_list(page);
		let left_list: Vec<PathBuf> = listed
			.iter()
			.filter(|draft| !self.is_settled(draft))
			.cloned()
			.collect();
		if left_list.is_empty() {
			fs::remove_file(page)
		} else if left_list.len() < listed.len() {
			lock.rewrite(&record_text(&left_list))
		} else {
			Ok(())
		}
	}
}

fn is_in_nested_repository(draft: &Path, root: &Path) -> bool {
	draft
		.ancestors()
		.skip(1)
		.take_while(|folder| *folder != root)
		.any(|folder| folder.join(".git").exists())
}

fn is_removable(draft: &Path, metadata: &Metadata) -> bool {
	let name = draft.file_name().unwrap_or_default().as_bytes();
	let is_last_name = is_held_name(name) && metadata.nlink() < 2;
	metadata.is_file() && is_draft_name(name) && !is_last_name
}
