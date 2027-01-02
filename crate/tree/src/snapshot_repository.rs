use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::Call;

use crate::git_env::{STEADY_CONFIG_LIST, scrubbed};
use crate::removal::removed;
use crate::snapshot_commit::{expected_commit, write_commit};
use crate::snapshot_store::CONFIG_LIST;
use crate::{Git, GitError, ObjectFormat, ObjectId};

const ALTERNATE_FILE: &str = "objects/info/alternates";
const CONFIG_FILE: &str = "config";
const EXCLUDE_FILE: &str = "info/exclude";
const HEAD_FILE: &str = "HEAD";
const INDEX_FILE_NAME: &str = "index";
const INFORMATION_FOLDER: &str = "info";
const LOOSE_PREFIX_SIZE: usize = 2;
const OBJECT_FOLDER: &str = "objects";
const REFERENCE_FOLDER: &str = "refs";
const REFERENCE_FORMAT: &str = "GIT_DEFAULT_REF_FORMAT";
const REFERENCE_KIND_LIST: [&str; 2] = ["heads", "tags"];

#[derive(Debug)]
pub(crate) struct SnapshotRepository<'capture> {
	alternate: Vec<u8>,
	config: String,
	directory: PathBuf,
	exclude: Option<Vec<u8>>,
	git: Git<'capture>,
	keeps_commit: bool,
	root: PathBuf,
}

impl<'capture> SnapshotRepository<'capture> {
	fn has_layout(&self) -> io::Result<bool> {
		if !fs::symlink_metadata(&self.directory)?.is_dir() {
			return Ok(false);
		}
		let mut found_map = folder_map(&self.directory)?;
		let index_is_folder = found_map.remove(&OsString::from(INDEX_FILE_NAME));
		let mut expected_map = BTreeMap::from(
			[
				(CONFIG_FILE, Kind::File),
				(HEAD_FILE, Kind::File),
				(OBJECT_FOLDER, Kind::Folder),
				(REFERENCE_FOLDER, Kind::Folder),
			]
			.map(|(name, kind)| (OsString::from(name), kind)),
		);
		if self.exclude.is_some() {
			let _: Option<Kind> = expected_map.insert(INFORMATION_FOLDER.into(), Kind::Folder);
		}
		Ok(found_map == expected_map
			&& index_is_folder.is_none_or(|kind| kind == Kind::File)
			&& self.has_no_reference()?)
	}

	fn has_no_reference(&self) -> io::Result<bool> {
		let folder = self.directory.join(REFERENCE_FOLDER);
		let expected_map =
			BTreeMap::from(REFERENCE_KIND_LIST.map(|name| (OsString::from(name), Kind::Folder)));
		if folder_map(&folder)? != expected_map {
			return Ok(false);
		}
		for name in REFERENCE_KIND_LIST {
			if !folder_map(&folder.join(name))?.is_empty() {
				return Ok(false);
			}
		}
		Ok(true)
	}

	pub(crate) fn hold(&self, tree: &ObjectId, index: &Path) -> Result<(), GitError> {
		if !self.is_of(tree).unwrap_or(false) {
			self.make(tree)?;
		}
		GitError::at(&self.directory.join(INDEX_FILE_NAME), |copy| {
			fs::copy(index, copy).map(drop)
		})
	}

	fn holds_exclude(&self) -> io::Result<bool> {
		self.exclude.as_ref().map_or(Ok(true), |expected| {
			fs::read(self.directory.join(EXCLUDE_FILE)).map(|found| found == *expected)
		})
	}

	fn is_of(&self, tree: &ObjectId) -> io::Result<bool> {
		let read = |name: &str| fs::read(self.directory.join(name));
		let commit = expected_commit(self.git.format(), tree);
		Ok(self.has_layout()?
			&& read(CONFIG_FILE)? == self.config.as_bytes()
			&& read(ALTERNATE_FILE)? == self.alternate
			&& self.holds_exclude()?
			&& read(HEAD_FILE)? == head_text(&commit).as_bytes()
			&& self.loose_path(&commit).is_file())
	}

	fn loose_path(&self, id: &ObjectId) -> PathBuf {
		let name = id.to_string();
		let (prefix, rest) = name.split_at_checked(LOOSE_PREFIX_SIZE).unwrap_or_default();
		self.directory.join(OBJECT_FOLDER).join(prefix).join(rest)
	}

	fn make(&self, tree: &ObjectId) -> Result<(), GitError> {
		GitError::at(&self.directory, removed)?;
		let format_name = match self.git.format() {
			ObjectFormat::Sha1 => "sha1",
			ObjectFormat::Sha256 => "sha256",
		};
		let call = Call::new("git", &self.root)
			.argument_list([
				"init",
				"--quiet",
				"--template=",
				&format!("--object-format={format_name}"),
			])
			.env(REFERENCE_FORMAT, "files");
		drop(self.git.passed(&scrubbed(call))?);
		self.write(CONFIG_FILE, self.config.as_bytes())?;
		self.write(ALTERNATE_FILE, &self.alternate)?;
		if let Some(exclude) = &self.exclude {
			GitError::at(&self.directory.join(INFORMATION_FOLDER), |folder| {
				fs::create_dir_all(folder)
			})?;
			self.write(EXCLUDE_FILE, exclude)?;
		}
		let commit = if self.keeps_commit {
			*tree
		} else {
			write_commit(&self.git, tree)?
		};
		self.write(HEAD_FILE, head_text(&commit).as_bytes())
	}

	pub(crate) fn new(source: &Git<'capture>, root: &Path, keeps_commit: bool) -> Self {
		let directory = root.join(".git");
		Self {
			alternate: alternate_line(&source.common_dir().join(OBJECT_FOLDER)),
			config: config_text(source.format()),
			exclude: fs::read(source.common_dir().join(EXCLUDE_FILE)).ok(),
			git: Git::new(
				source.capture(),
				source.format(),
				directory.clone(),
				directory.clone(),
				Some(root.to_path_buf()),
			),
			directory,
			keeps_commit,
			root: root.to_path_buf(),
		}
	}

	fn write(&self, name: &str, content: &[u8]) -> Result<(), GitError> {
		GitError::at(&self.directory.join(name), |path| fs::write(path, content))
	}
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
	File,
	Folder,
	Symlink,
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

fn config_text(format: ObjectFormat) -> String {
	let format_text = match format {
		ObjectFormat::Sha1 => "[core]\n\trepositoryformatversion = 0\n\tbare = false\n",
		ObjectFormat::Sha256 => {
			"[core]\n\trepositoryformatversion = 1\n\tbare = false\n[extensions]\n\tobjectformat = sha256\n"
		}
	};
	STEADY_CONFIG_LIST
		.iter()
		.chain(&CONFIG_LIST)
		.filter_map(|(key, value)| Some((key.split_once('.')?, value)))
		.fold(format_text.to_owned(), |text, ((section, name), value)| {
			format!("{text}[{section}]\n\t{name} = {value}\n")
		})
}

fn folder_map(folder: &Path) -> io::Result<BTreeMap<OsString, Kind>> {
	fs::read_dir(folder)?
		.map(|entry| {
			let found = entry?;
			let file_type = found.file_type()?;
			let kind = if file_type.is_dir() {
				Kind::Folder
			} else if file_type.is_symlink() {
				Kind::Symlink
			} else {
				Kind::File
			};
			Ok((found.file_name(), kind))
		})
		.collect()
}

fn head_text(commit: &ObjectId) -> String {
	format!("{commit}\n")
}
