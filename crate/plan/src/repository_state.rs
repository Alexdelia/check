use std::cell::OnceCell;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use tree::{Git, GitError};
use workspace::View;

use crate::entry_text::entry_text;

const ABSENT: &str = "absent";
const ALTERNATE_FILE: &str = "info/alternates";
const DOMAIN: &str = "check repository state";
const FORMAT_VERSION: u32 = 2;
const INDEX: &str = "index";
const INDEX_ARGUMENT_LIST: [&str; 4] = ["ls-files", "--stage", "-v", "-z"];
const OBJECT_FOLDER: &str = "objects";
const PACK_END: &str = "idx";
const PACK_FOLDER: &str = "pack";
const SHARED_INDEX_START: &[u8] = b"sharedindex.";

#[derive(Debug)]
pub(crate) struct RepositoryState<'view> {
	judged_index: Option<&'view Path>,
	view: &'view View<'view>,
	whole: OnceCell<Key>,
}

impl<'view> RepositoryState<'view> {
	fn index_file(&self, path: &Path) -> PathBuf {
		let own = self.view.git.map(|git| git.git_dir().join(INDEX));
		match self.judged_index {
			Some(judged) if own.as_deref() == Some(path) || path == self.place_index() => {
				judged.to_path_buf()
			}
			Some(_) | None => path.with_file_name(INDEX),
		}
	}

	fn index_text(&self, path: &Path) -> io::Result<String> {
		let state = self
			.view
			.git
			.and_then(|git| git.index_state(&self.index_file(path)));
		state.map_or_else(
			|| self.whole().map(|key| key.to_string()),
			|known| Ok(known.to_string()),
		)
	}

	pub(crate) const fn new(view: &'view View<'view>, judged_index: Option<&'view Path>) -> Self {
		Self {
			judged_index,
			view,
			whole: OnceCell::new(),
		}
	}

	fn object_folder(&self, loose: &Path) -> PathBuf {
		self.view.git.map_or_else(
			|| loose.ancestors().nth(2).unwrap_or(loose).to_path_buf(),
			|git| git.common_dir().join(OBJECT_FOLDER),
		)
	}

	pub(crate) fn of(&self, path: &Path) -> io::Result<String> {
		let is_index = path.file_name().is_some_and(|name| {
			name == INDEX || name.as_bytes().starts_with(SHARED_INDEX_START)
		});
		if is_index {
			self.index_text(path)
		} else {
			lack_text(&self.object_folder(path))
		}
	}

	fn place_index(&self) -> PathBuf {
		self.view.place.join(".git").join(INDEX)
	}

	fn push_git(encoder: &mut KeyEncoder, git: &Git<'static>) -> io::Result<()> {
		let head = git.head().map_err(io::Error::other)?;
		encoder.push_text(&head.map_or_else(|| ABSENT.to_owned(), |commit| commit.to_string()));
		let index = git.call(&INDEX_ARGUMENT_LIST).map_err(io::Error::other)?;
		encoder.push_byte_list(&index.stdout);
		match git.index_tree(None) {
			Ok(_) | Err(GitError::Unmerged { path: _ }) => Ok(()),
			Err(error) => Err(io::Error::other(error)),
		}
	}

	fn whole(&self) -> io::Result<Key> {
		if let Some(known) = self.whole.get() {
			return Ok(*known);
		}
		let found = self.whole_key()?;
		Ok(*self.whole.get_or_init(|| found))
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
			Self::push_git(&mut encoder, git)?;
		}
		Ok(encoder.key())
	}
}

fn lack_text(object_folder: &Path) -> io::Result<String> {
	let mut pack_list = Vec::new();
	for entry in present(fs::read_dir(object_folder.join(PACK_FOLDER)))?
		.into_iter()
		.flatten()
	{
		let name = PathBuf::from(entry?.file_name());
		if name.extension().is_some_and(|end| end == PACK_END) {
			pack_list.push(name);
		}
	}
	pack_list.sort_unstable();
	let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
	encoder.push_count(pack_list.len());
	for name in &pack_list {
		encoder.push_byte_list(name.as_os_str().as_bytes());
	}
	let alternate = present(fs::read(object_folder.join(ALTERNATE_FILE)))?;
	encoder.push_byte_list(&alternate.unwrap_or_default());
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
