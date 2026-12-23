use std::borrow::Cow;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::SeedReport;
use crate::folder_copy::{copy_folder, entry_list};

pub(crate) const BUILD_FOLDER: &str = "build";
const DEPENDENCY_EXTENSION: &str = "d";
const ENV_INSTRUCTION: &str = "rustc-env=";
const FINGERPRINT_FOLDER: &str = "fingerprint";
const GENERATED_DEPTH: usize = 4;
const IMMUTABLE_FOLDER_LIST: [&str; 3] = ["/git/checkouts/", "/nix/store/", "/registry/src/"];
const INSTRUCTION_FILE: &str = "run/stdout";
const OUTPUT_FOLDER: &str = "out";
const SCRIPT_FOLDER_FILE: &str = "run/root-output";
const UNIT_NAME_SIZE: usize = 16;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UnitFolder(PathBuf);

type Fingerprint = Vec<(OsString, u64, SystemTime)>;

impl UnitFolder {
	pub(crate) fn copy(&self, to: &Path) -> io::Result<Option<SeedReport>> {
		let before = self.fingerprint()?;
		if !before.iter().any(|entry| entry.0 == *"invoked.timestamp") && !self.is_script_run() {
			return Ok(None);
		}
		let copied = copy_folder(&self.0, to)?;
		if self.fingerprint()? == before {
			return Ok(Some(SeedReport { unit: 1, ..copied }));
		}
		fs::remove_dir_all(to)?;
		Ok(None)
	}

	fn fingerprint(&self) -> io::Result<Fingerprint> {
		entry_list(&self.0.join(FINGERPRINT_FOLDER))?
			.into_iter()
			.map(|path| {
				let metadata = fs::metadata(&path)?;
				let name = path.file_name().unwrap_or_default().to_owned();
				Ok((name, metadata.len(), metadata.modified()?))
			})
			.collect()
	}

	fn hands_out_its_folder(&self) -> bool {
		let text = |name| {
			let content = fs::read(self.0.join(name)).unwrap_or_default();
			String::from_utf8_lossy(&content).into_owned()
		};
		let folder = text(SCRIPT_FOLDER_FILE);
		text(INSTRUCTION_FILE)
			.lines()
			.any(|line| line.contains(ENV_INSTRUCTION) && line.contains(folder.trim()))
	}

	pub(crate) fn is_movable(&self) -> io::Result<bool> {
		Ok(!self.hands_out_its_folder()
			&& self
				.source_list()?
				.iter()
				.all(|source| is_immutable(Path::new(source))))
	}

	fn is_script_run(&self) -> bool {
		self.0.join(INSTRUCTION_FILE).is_file()
	}

	pub(crate) fn name(&self) -> OsString {
		self.0.file_name().unwrap_or_default().to_owned()
	}

	pub(crate) fn open(path: PathBuf) -> Option<Self> {
		let name = path.file_name()?.to_str()?;
		let is_unit = is_unit_name(name) && path.join(FINGERPRINT_FOLDER).is_dir();
		is_unit.then_some(Self(path))
	}

	fn source_list(&self) -> io::Result<Vec<String>> {
		let output = self.0.join(OUTPUT_FOLDER);
		if self.is_script_run() || !output.is_dir() {
			return Ok(Vec::new());
		}
		let mut source_list = Vec::new();
		for path in entry_list(&output)? {
			if path
				.extension()
				.is_some_and(|extension| extension == DEPENDENCY_EXTENSION)
			{
				let content = fs::read(&path)?;
				source_list.extend(
					String::from_utf8_lossy(&content)
						.lines()
						.filter_map(|line| line.strip_suffix(':'))
						.map(|source| source.replace("\\ ", " ")),
				);
			}
		}
		Ok(source_list)
	}
}

fn is_generated(source: &Path) -> bool {
	let part_list: Vec<Cow<'_, str>> = source
		.components()
		.map(|part| part.as_os_str().to_string_lossy())
		.collect();
	part_list
		.windows(GENERATED_DEPTH)
		.any(|window| match window {
			[build, _, unit, output] => {
				build == BUILD_FOLDER && is_unit_name(unit) && output == OUTPUT_FOLDER
			}
			_ => false,
		})
}

fn is_immutable(source: &Path) -> bool {
	let text = source.to_string_lossy();
	source.is_absolute()
		&& (is_generated(source)
			|| IMMUTABLE_FOLDER_LIST
				.iter()
				.any(|folder| text.contains(folder)))
}

fn is_unit_name(name: &str) -> bool {
	name.len() == UNIT_NAME_SIZE && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}
