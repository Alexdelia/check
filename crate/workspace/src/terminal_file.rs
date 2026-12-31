use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use environment::{ACTIVE_ENVIRONMENT_LIST, Caller, terminal_variable_map};
use serde::{Deserialize, Serialize};
use shell::Literal;
use tempfile::NamedTempFile;

use crate::RepositoryFolder;
use crate::movable_value::{inside, movable, placed};

const LARGEST: u64 = 0x10_0000;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TerminalFile {
	pub folder_list: Vec<PathBuf>,
	pub variable_map: BTreeMap<OsString, OsString>,
}

#[derive(Default, Deserialize, Serialize)]
struct Document {
	folder: Vec<Literal>,
	variable: Vec<(Literal, Literal)>,
}

impl TerminalFile {
	#[must_use]
	pub fn completed(caller: &Caller, folder: &RepositoryFolder, root: &Path) -> Caller {
		Self::read(folder, root).map_or_else(
			|| caller.clone(),
			|known| caller.completed(known.folder_list, &known.variable_map),
		)
	}

	#[must_use]
	pub fn of(caller: &Caller) -> Self {
		Self {
			folder_list: caller.search_path(),
			variable_map: terminal_variable_map(caller),
		}
	}

	#[must_use]
	pub fn read(folder: &RepositoryFolder, root: &Path) -> Option<Self> {
		let path = folder.terminal();
		let is_small = fs::metadata(&path).is_ok_and(|metadata| metadata.len() <= LARGEST);
		let text = is_small.then(|| fs::read(&path).ok()).flatten()?;
		let document: Document = serde_json::from_slice(&text).ok()?;
		Some(Self {
			folder_list: document
				.folder
				.iter()
				.map(|given| PathBuf::from(OsStr::from_bytes(given.as_ref())))
				.filter(|given| given.is_absolute() && given.is_dir())
				.collect(),
			variable_map: placed_map(&document.variable, root),
		})
	}

	fn text(&self, root: &Path) -> io::Result<Vec<u8>> {
		let document = Document {
			folder: self
				.folder_list
				.iter()
				.filter(|given| inside(given, root).is_none())
				.map(|given| Literal::from(given.as_os_str().as_bytes()))
				.collect(),
			variable: self
				.variable_map
				.iter()
				.map(|(name, value)| {
					(
						Literal::from(name.as_bytes()),
						Literal::from(movable(value, root).as_slice()),
					)
				})
				.collect(),
		};
		serde_json::to_vec(&document).map_err(io::Error::other)
	}

	pub fn write(&self, folder: &RepositoryFolder, root: &Path) -> io::Result<()> {
		let text = self.text(root)?;
		let path = folder.terminal();
		if fs::read(&path).is_ok_and(|known| known == text) {
			return Ok(());
		}
		fs::create_dir_all(folder.root())?;
		let mut file = NamedTempFile::new_in(folder.root())?;
		file.write_all(&text)?;
		file.persist(path)
			.map(drop)
			.map_err(|refused| refused.error)
	}
}

fn placed_map(known_list: &[(Literal, Literal)], root: &Path) -> BTreeMap<OsString, OsString> {
	let active_list: Vec<PathBuf> = known_list
		.iter()
		.filter(|(name, _)| {
			ACTIVE_ENVIRONMENT_LIST
				.iter()
				.any(|known| name.as_ref() == known.as_bytes())
		})
		.filter_map(|(_, value)| placed(value.as_ref(), root, &[]).map(PathBuf::from))
		.collect();
	known_list
		.iter()
		.filter_map(|(name, value)| {
			let given = placed(value.as_ref(), root, &active_list)?;
			Some((OsStr::from_bytes(name.as_ref()).to_owned(), given))
		})
		.collect()
}
