use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tree::ObjectId;

use crate::kept_input::KeptInput;

const BUILD_SCRIPT: &str = "build.rs";
const FILE_SUFFIX: &str = ".input.json";
const MODULE_FILE: &str = "mod.rs";
const TRACKING_INSTRUCTION: &str = "rerun-if-changed";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StaleGuard {
	file: PathBuf,
	setting: String,
	target_dir: PathBuf,
}

impl StaleGuard {
	pub fn is_stale(
		&self,
		input_map: &BTreeMap<PathBuf, ObjectId>,
		root: &Path,
	) -> io::Result<bool> {
		if !holds_something(&self.target_dir)? {
			return Ok(false);
		}
		let Some(kept) = self.kept().filter(|kept| kept.setting == self.setting) else {
			return Ok(true);
		};
		for (path, id) in input_map {
			let known = kept.input_map.get(path);
			if known.is_none() && is_second_module(input_map, path) {
				return Ok(true);
			}
			if known != Some(id) && is_old(&root.join(path), kept.started)? {
				return Ok(true);
			}
		}
		Ok(kept
			.input_map
			.keys()
			.any(|path| !input_map.contains_key(path) && has_blind_script(input_map, root, path)))
	}

	pub fn keep(
		&self,
		input_map: &BTreeMap<PathBuf, ObjectId>,
		started: SystemTime,
	) -> io::Result<()> {
		self.write(&KeptInput {
			input_map: input_map.clone(),
			setting: self.setting.clone(),
			started,
		})
	}

	fn kept(&self) -> Option<KeptInput> {
		KeptInput::from_json(&fs::read(&self.file).ok()?)
	}

	#[must_use]
	pub fn new(target_dir: &Path) -> Self {
		let mut file = target_dir.as_os_str().to_owned();
		file.push(FILE_SUFFIX);
		Self {
			file: file.into(),
			setting: String::new(),
			target_dir: target_dir.to_path_buf(),
		}
	}

	pub fn settle(&self, root: &Path) -> io::Result<()> {
		let Some(mut kept) = self.kept() else {
			return Ok(());
		};
		let count = kept.input_map.len();
		let started = kept.started;
		kept.input_map.retain(|path, _| {
			fs::symlink_metadata(root.join(path))
				.is_ok_and(|metadata| changed(&metadata).is_some_and(|time| time <= started))
		});
		if kept.input_map.len() == count {
			return Ok(());
		}
		self.write(&kept)
	}

	pub(crate) fn with_setting(self, setting: &str) -> Self {
		Self {
			setting: setting.to_owned(),
			..self
		}
	}

	fn write(&self, kept: &KeptInput) -> io::Result<()> {
		if let Some(parent) = self.file.parent() {
			fs::create_dir_all(parent)?;
		}
		let mut temporary = self.file.clone().into_os_string();
		temporary.push(format!(".{process}", process = process::id()));
		fs::write(&temporary, kept.to_json()?)?;
		fs::rename(&temporary, &self.file)
	}
}

fn changed(metadata: &Metadata) -> Option<SystemTime> {
	let second = u64::try_from(metadata.ctime()).ok()?;
	let nanosecond = u32::try_from(metadata.ctime_nsec()).ok()?;
	UNIX_EPOCH.checked_add(Duration::new(second, nanosecond))
}

fn has_blind_script(input_map: &BTreeMap<PathBuf, ObjectId>, root: &Path, deleted: &Path) -> bool {
	deleted
		.ancestors()
		.skip(1)
		.map(|folder| folder.join(BUILD_SCRIPT))
		.filter(|script| input_map.contains_key(script))
		.any(|script| {
			fs::read(root.join(script)).map_or(true, |content| {
				!String::from_utf8_lossy(&content).contains(TRACKING_INSTRUCTION)
			})
		})
}

fn holds_something(folder: &Path) -> io::Result<bool> {
	match fs::read_dir(folder) {
		Ok(mut entry_list) => Ok(entry_list.next().is_some()),
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
		Err(error) => Err(error),
	}
}

fn is_second_module(input_map: &BTreeMap<PathBuf, ObjectId>, path: &Path) -> bool {
	let is_folder_root = path.file_name() == Some(OsStr::new(MODULE_FILE));
	let other = if is_folder_root {
		path.parent().map(|folder| folder.with_extension("rs"))
	} else {
		Some(path.with_extension("").join(MODULE_FILE))
	};
	other.is_some_and(|found| input_map.contains_key(&found))
}

fn is_old(path: &Path, started: SystemTime) -> io::Result<bool> {
	for metadata in [fs::symlink_metadata(path), fs::metadata(path)] {
		match metadata {
			Ok(found) if found.modified()? <= started => return Ok(true),
			Ok(_) => {}
			Err(error)
				if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {}
			Err(error) => return Err(error),
		}
	}
	Ok(false)
}
