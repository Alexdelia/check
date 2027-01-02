use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::folder_copy::entry_list;

pub(super) const RECORD_FILE: &str = "check-unit.json";
const BEGUN_LIST: [&str; 2] = ["dep-", "output-"];
const DOCUMENT: &str = "doc-";
const INVOKED: &str = "invoked.timestamp";
const JSON: &str = "json";
const SCRIPT_RUN: &str = "run-build-script-";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Layout {
	New,
	Old,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct UnitPlace {
	pub fingerprint: PathBuf,
	pub hash: String,
	pub layout: Layout,
	pub output_list: Vec<PathBuf>,
	pub own_folder: PathBuf,
	pub package: String,
}

impl UnitPlace {
	pub(super) fn description_file(&self) -> Option<PathBuf> {
		let target = self.target_file()?;
		Some(target.with_file_name(format!("{name}.{JSON}", name = self.target_name()?)))
	}

	pub(super) fn document_name(&self) -> Option<String> {
		let (_, name) = self
			.target_name()?
			.strip_prefix(DOCUMENT)?
			.split_once('-')
			.map(|(kind, name)| (kind.to_owned(), name.replace('-', "_")))?;
		Some(name)
	}

	pub(super) fn file_list(&self) -> io::Result<Vec<PathBuf>> {
		let mut file_list = self.output_list.clone();
		file_list.extend(
			entry_list(&self.fingerprint)?
				.into_iter()
				.filter(|path| path.file_name() != Some(OsStr::new(RECORD_FILE))),
		);
		Ok(file_list)
	}

	pub(super) fn fingerprint_hash(&self) -> Option<String> {
		fs::read_to_string(self.target_file()?)
			.ok()
			.filter(|text| !text.is_empty())
	}

	pub(super) fn instruction_file(&self) -> Option<PathBuf> {
		let name = match self.layout {
			Layout::New => "run/stdout",
			Layout::Old => "output",
		};
		self.is_script_run().then(|| self.own_folder.join(name))
	}

	pub(super) fn is_done(&self) -> bool {
		self.target_file()
			.and_then(|path| fs::metadata(path).ok())
			.is_some_and(|metadata| metadata.len() > 0)
	}

	pub(super) fn is_script_run(&self) -> bool {
		self.target_name()
			.is_some_and(|name| name.starts_with(SCRIPT_RUN))
	}

	pub(super) fn make_old(&self) -> io::Result<()> {
		if let Some(instruction) = self.instruction_file() {
			removed(fs::remove_file(instruction))?;
		}
		removed(fs::remove_dir_all(&self.fingerprint))
	}

	pub(super) fn record_file(&self) -> PathBuf {
		self.fingerprint.join(RECORD_FILE)
	}

	fn target_file(&self) -> Option<PathBuf> {
		entry_list(&self.fingerprint)
			.unwrap_or_default()
			.into_iter()
			.find(|path| {
				let name = path.file_name().unwrap_or_default().to_string_lossy();
				name != INVOKED
					&& path
						.extension()
						.is_none_or(|extension| extension != JSON && extension != "timestamp")
					&& !BEGUN_LIST.iter().any(|start| name.starts_with(start))
			})
	}

	fn target_name(&self) -> Option<String> {
		let path = self.target_file()?;
		Some(path.file_name()?.to_string_lossy().into_owned())
	}
}

fn removed(end: io::Result<()>) -> io::Result<()> {
	end.or_else(|error| {
		if error.kind() == io::ErrorKind::NotFound {
			Ok(())
		} else {
			Err(error)
		}
	})
}

pub(crate) fn whole_file_list(folder: &Path) -> Vec<PathBuf> {
	let mut file_list = Vec::new();
	for path in entry_list(folder).unwrap_or_default() {
		if path
			.symlink_metadata()
			.is_ok_and(|metadata| metadata.is_dir())
		{
			file_list.extend(whole_file_list(&path));
		} else {
			file_list.push(path);
		}
	}
	file_list
}
