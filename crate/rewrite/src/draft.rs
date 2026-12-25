use std::fs::{self, DirEntry, Metadata, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{MetadataExt as _, fchown};
use std::path::Path;
use std::process;

use tempfile::{Builder, NamedTempFile, TempPath};

const DRAFT_PREFIX: &str = ".check-";
const HELD_SUFFIX: &str = ".held";
const PROCESS_FOLDER: &str = "/proc";
const RANDOM_LENGTH: usize = 6;

pub(crate) fn draft(folder: &Path, content: &[u8]) -> io::Result<NamedTempFile> {
	let mut draft = Builder::new()
		.prefix(&own_prefix())
		.rand_bytes(RANDOM_LENGTH)
		.tempfile_in(folder)?;
	draft.write_all(content)?;
	draft.as_file().sync_data()?;
	Ok(draft)
}

pub(crate) fn dress(draft: &NamedTempFile, original: &Metadata) -> io::Result<()> {
	let file = draft.as_file();
	let own = file.metadata()?;
	if (own.uid(), own.gid()) != (original.uid(), original.gid()) {
		fchown(file, Some(original.uid()), Some(original.gid()))?;
	}
	file.set_permissions(original.permissions())
}

pub(crate) fn held(target: &Path, folder: &Path) -> io::Result<TempPath> {
	Builder::new()
		.prefix(&own_prefix())
		.rand_bytes(RANDOM_LENGTH)
		.suffix(HELD_SUFFIX)
		.make_in(folder, |place| fs::hard_link(target, place))
		.map(NamedTempFile::into_temp_path)
}

pub(crate) fn sweep(folder: &Path) {
	if !Path::new(PROCESS_FOLDER).join("self").exists() {
		return;
	}
	for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
		if is_abandoned(&entry) {
			let _: Option<()> = fs::remove_file(entry.path()).ok();
		}
	}
}

pub(crate) fn verify_writable(target: &Path) -> io::Result<()> {
	OpenOptions::new().write(true).open(target).map(drop)
}

fn is_abandoned(entry: &DirEntry) -> bool {
	let name = entry.file_name();
	let Some(owner) = owner(name.as_bytes()) else {
		return false;
	};
	let is_only_name = |metadata: &Metadata| {
		name.as_bytes().ends_with(HELD_SUFFIX.as_bytes()) && metadata.nlink() < 2
	};
	!Path::new(PROCESS_FOLDER).join(owner).exists()
		&& entry
			.metadata()
			.is_ok_and(|metadata| metadata.is_file() && !is_only_name(&metadata))
}

fn own_prefix() -> String {
	format!("{DRAFT_PREFIX}{process}-", process = process::id())
}

fn owner(name: &[u8]) -> Option<&str> {
	let (process, random) = str::from_utf8(name)
		.ok()?
		.strip_prefix(DRAFT_PREFIX)?
		.split_once('-')?;
	let letters = random
		.strip_suffix(HELD_SUFFIX)
		.unwrap_or(random)
		.as_bytes();
	let is_own_name = !process.is_empty()
		&& process.bytes().all(|byte| byte.is_ascii_digit())
		&& letters.len() == RANDOM_LENGTH
		&& letters.iter().all(u8::is_ascii_alphanumeric);
	is_own_name.then_some(process)
}
