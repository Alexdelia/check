use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use crate::trouble::{Attempt, OnDisk as _, Trouble};

const EXECUTABLE_MODE: u32 = 0o755;

pub(crate) type StartMap = BTreeMap<String, u64>;

#[derive(Clone, Debug)]
pub(crate) struct StartCount {
	log: PathBuf,
}

impl StartCount {
	pub(crate) const fn new(log: PathBuf) -> Self {
		Self { log }
	}

	pub(crate) fn opened(&self) -> Attempt<()> {
		self.log.parent().map_or(Ok(()), |parent| {
			fs::create_dir_all(parent).at("make", parent)
		})
	}

	pub(crate) fn taken(&self) -> Attempt<StartMap> {
		let text = match fs::read_to_string(&self.log) {
			Ok(text) => text,
			Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
			Err(error) => return Err(error).at("read", &self.log),
		};
		if !text.is_empty() {
			fs::write(&self.log, "").at("write", &self.log)?;
		}
		let mut found = StartMap::new();
		for name in text.lines() {
			let count = found.entry(name.to_owned()).or_default();
			*count = count.saturating_add(1);
		}
		Ok(found)
	}

	pub(crate) fn written(
		&self,
		folder: &Path,
		name_list: &[String],
		search_path: &OsStr,
	) -> Attempt<()> {
		fs::create_dir_all(folder).at("make", folder)?;
		let shell = program("bash", search_path)?;
		for name in name_list {
			let real = program(name, search_path)?;
			let text = format!(
				"#!{shell}\nprintf '%s\\n' '{name}' >>'{log}'\nexec '{real}' \"$@\"\n",
				log = self.log.display(),
				real = real.display(),
				shell = shell.display()
			);
			let path = folder.join(name);
			fs::write(&path, text).at("write", &path)?;
			fs::set_permissions(&path, Permissions::from_mode(EXECUTABLE_MODE))
				.at("change the mode of", &path)?;
		}
		Ok(())
	}
}

fn program(name: &str, search_path: &OsStr) -> Attempt<PathBuf> {
	env::split_paths(search_path)
		.map(|folder| folder.join(name))
		.find(|path| path.is_file())
		.ok_or_else(|| Trouble::Plan(format!("`{name}` is not on PATH")))
}
