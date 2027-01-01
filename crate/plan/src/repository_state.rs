use std::cell::OnceCell;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::{ContentHash, Key, KeyEncoder};
use tree::Git;
use workspace::View;

use crate::entry_text::entry_text;

const ABSENT: &str = "absent";
const DOMAIN: &str = "check repository state";
const FORMAT_VERSION: u32 = 1;
const INDEX: &str = "index";
const KNOWN: &str = "known";
const LOCK: &str = ".lock";
const OBJECT_FOLDER: &str = "objects";
const PACKED: &str = "packed-refs";

#[derive(Debug)]
pub(crate) struct RepositoryState<'view> {
	view: &'view View<'view>,
	whole: OnceCell<Key>,
}

impl<'view> RepositoryState<'view> {
	pub(crate) const fn new(view: &'view View<'view>) -> Self {
		Self {
			view,
			whole: OnceCell::new(),
		}
	}

	pub(crate) fn of(&self, path: &Path) -> io::Result<String> {
		let whole = if let Some(known) = self.whole.get() {
			*known
		} else {
			let found = whole_key(self.view)?;
			*self.whole.get_or_init(|| found)
		};
		Ok(format!("{whole} {own}", own = own_text(path)?))
	}
}

fn content_text(path: &Path) -> io::Result<String> {
	absent_or(fs::read(path).map(|content| ContentHash::of(&content).to_string()))
}

fn absent_or(found: io::Result<String>) -> io::Result<String> {
	match found {
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(ABSENT.to_owned())
		}
		other => other,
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

fn own_text(path: &Path) -> io::Result<String> {
	let is_known_by_the_whole = path.file_name().is_some_and(|name| name == INDEX)
		|| path.iter().any(|name| name == OBJECT_FOLDER);
	if is_known_by_the_whole {
		Ok(KNOWN.to_owned())
	} else if path.is_dir() {
		absent_or(folder_text(path))
	} else {
		content_text(path)
	}
}

fn push_git(encoder: &mut KeyEncoder, git: &Git<'static>) -> io::Result<()> {
	let head = git.head().map_err(io::Error::other)?;
	encoder.push_text(&head.map_or_else(|| ABSENT.to_owned(), |commit| commit.to_string()));
	for (path, entry) in git.index_tree(None).map_err(io::Error::other)?.iter() {
		encoder.push_byte_list(path.as_os_str().as_bytes());
		encoder.push_text(&entry_text(entry));
	}
	encoder.push_text(&content_text(&git.common_dir().join(PACKED))?);
	Ok(())
}

fn whole_key(view: &View<'_>) -> io::Result<Key> {
	let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
	for (path, entry) in view.listing.tree.iter() {
		encoder.push_byte_list(path.as_os_str().as_bytes());
		encoder.push_text(&entry_text(entry));
	}
	encoder.push_count(view.listing.untracked_set.len());
	for path in &view.listing.untracked_set {
		encoder.push_byte_list(path.as_os_str().as_bytes());
	}
	if let Some(git) = view.git {
		push_git(&mut encoder, git)?;
	}
	Ok(encoder.key())
}
