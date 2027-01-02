use std::cell::OnceCell;
use std::fs;
use std::io::{self, ErrorKind};
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::{Key, KeyEncoder};
use trace::StampTable;
use tree::{Git, GitError};
use workspace::View;

use crate::entry_text::entry_text;

const ABSENT: &str = "absent";
const DOMAIN: &str = "check repository state";
const FORMAT_VERSION: u32 = 1;
const INDEX: &str = "index";
const INDEX_ARGUMENT_LIST: [&str; 4] = ["ls-files", "--stage", "-v", "-z"];
const KNOWN: &str = "known";
const LOCK: &str = ".lock";
const OBJECT_FOLDER: &str = "objects";
const PACKED: &str = "packed-refs";
const REPOSITORY: &str = ".git";
const SPECIAL: &str = "special";

#[derive(Debug)]
pub(crate) struct RepositoryState<'view> {
	stamp_table: &'view StampTable,
	view: &'view View<'view>,
	whole: OnceCell<Key>,
}

impl<'view> RepositoryState<'view> {
	fn content_text(&self, path: &Path) -> io::Result<String> {
		let Some(metadata) = present(fs::metadata(path))? else {
			return Ok(ABSENT.to_owned());
		};
		if !metadata.is_file() {
			return Ok(SPECIAL.to_owned());
		}
		let content = present(self.stamp_table.content(path, &metadata))?;
		Ok(content.unwrap_or_else(|| ABSENT.to_owned()))
	}

	fn is_known_by_the_whole(&self, path: &Path) -> bool {
		let own = self.view.place.join(REPOSITORY);
		let git = self.view.git;
		let is_index = iter::once(own.as_path())
			.chain(git.map(Git::git_dir))
			.any(|folder| path == folder.join(INDEX));
		is_index
			|| iter::once(own.as_path())
				.chain(git.map(Git::git_dir))
				.chain(git.map(Git::common_dir))
				.any(|folder| path.starts_with(folder.join(OBJECT_FOLDER)))
	}

	pub(crate) const fn new(view: &'view View<'view>, stamp_table: &'view StampTable) -> Self {
		Self {
			stamp_table,
			view,
			whole: OnceCell::new(),
		}
	}

	pub(crate) fn of(&self, path: &Path) -> io::Result<String> {
		let whole = if let Some(known) = self.whole.get() {
			*known
		} else {
			let found = self.whole_key()?;
			*self.whole.get_or_init(|| found)
		};
		Ok(format!("{whole} {own}", own = self.own_text(path)?))
	}

	fn own_text(&self, path: &Path) -> io::Result<String> {
		if self.is_known_by_the_whole(path) {
			Ok(KNOWN.to_owned())
		} else if path.is_dir() {
			Ok(present(folder_text(path))?.unwrap_or_else(|| ABSENT.to_owned()))
		} else {
			self.content_text(path)
		}
	}

	fn push_git(&self, encoder: &mut KeyEncoder, git: &Git<'static>) -> io::Result<()> {
		let head = git.head().map_err(io::Error::other)?;
		encoder.push_text(&head.map_or_else(|| ABSENT.to_owned(), |commit| commit.to_string()));
		let index = git.call(&INDEX_ARGUMENT_LIST).map_err(io::Error::other)?;
		encoder.push_byte_list(&index.stdout);
		match git.index_tree(None) {
			Ok(tree) => encoder.push_count(tree.iter().count()),
			Err(GitError::Unmerged { path }) => encoder.push_byte_list(path.as_os_str().as_bytes()),
			Err(error) => return Err(io::Error::other(error)),
		}
		encoder.push_text(&self.content_text(&git.common_dir().join(PACKED))?);
		Ok(())
	}

	fn whole_key(&self) -> io::Result<Key> {
		let listing = self.view.listing;
		let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
		for (path, entry) in listing.tree.iter() {
			encoder.push_byte_list(path.as_os_str().as_bytes());
			encoder.push_text(&entry_text(entry));
		}
		encoder.push_count(listing.untracked_set.len());
		for path in &listing.untracked_set {
			encoder.push_byte_list(path.as_os_str().as_bytes());
		}
		if let Some(git) = self.view.git {
			self.push_git(&mut encoder, git)?;
		}
		Ok(encoder.key())
	}
}

fn folder_text(path: &Path) -> io::Result<String> {
	let mut name_list = Vec::new();
	for entry in fs::read_dir(path)? {
		let name = entry?.file_name();
		if !name.as_bytes().ends_with(LOCK.as_bytes()) {
			name_list.push(name);
		}
	}
	name_list.sort_unstable();
	let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
	for name in &name_list {
		encoder.push_byte_list(name.as_bytes());
	}
	Ok(encoder.key().to_string())
}

fn present<Found>(found: io::Result<Found>) -> io::Result<Option<Found>> {
	match found {
		Ok(known) => Ok(Some(known)),
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(None)
		}
		Err(error) => Err(error),
	}
}
