use std::fs::{self, DirEntry, File, Metadata, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{MetadataExt as _, fchown};
use std::path::Path;
use std::process;

use tempfile::{Builder, NamedTempFile, TempPath};
use tree::{DRAFT_RANDOM_LENGTH, HELD_DRAFT_SUFFIX, draft_owner, draft_prefix};

use crate::plain_file::is_same_file;

const PROCESS_FOLDER: &str = "/proc";

pub(crate) fn draft(folder: &Path, content: &[u8]) -> io::Result<TempPath> {
	let mut draft = Builder::new()
		.prefix(&draft_prefix(process::id()))
		.rand_bytes(DRAFT_RANDOM_LENGTH)
		.tempfile_in(folder)?;
	draft.write_all(content)?;
	draft.as_file().sync_data()?;
	Ok(draft.into_temp_path())
}

pub(crate) fn dress(draft: &Path, original: &Metadata) -> io::Result<()> {
	let file = File::open(draft)?;
	let own = file.metadata()?;
	if (own.uid(), own.gid()) != (original.uid(), original.gid()) {
		fchown(&file, Some(original.uid()), Some(original.gid()))?;
	}
	file.set_permissions(original.permissions())
}

pub(crate) fn has_other_name(folder: &Path, original: &Metadata) -> bool {
	let is_held_name = |entry: &DirEntry| {
		is_held(entry.file_name().as_bytes())
			&& entry
				.metadata()
				.is_ok_and(|metadata| is_same_file(&metadata, original))
	};
	let other_count = original.nlink().saturating_sub(1);
	if other_count == 0 {
		return false;
	}
	let held_list = fs::read_dir(folder).into_iter().flatten().flatten();
	u64::try_from(held_list.filter(is_held_name).count())
		.is_ok_and(|held_count| held_count < other_count)
}

pub(crate) fn held(target: &Path, folder: &Path) -> io::Result<TempPath> {
	Builder::new()
		.prefix(&draft_prefix(process::id()))
		.rand_bytes(DRAFT_RANDOM_LENGTH)
		.suffix(HELD_DRAFT_SUFFIX)
		.make_in(folder, |place| fs::hard_link(target, place))
		.map(NamedTempFile::into_temp_path)
}

pub fn sweep(folder: &Path) {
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
	let Some(owner) = draft_owner(name.as_bytes()) else {
		return false;
	};
	let is_only_name = |metadata: &Metadata| is_held(name.as_bytes()) && metadata.nlink() < 2;
	!Path::new(PROCESS_FOLDER).join(owner).exists()
		&& entry
			.metadata()
			.is_ok_and(|metadata| metadata.is_file() && !is_only_name(&metadata))
}

fn is_held(name: &[u8]) -> bool {
	draft_owner(name).is_some() && name.ends_with(HELD_DRAFT_SUFFIX.as_bytes())
}
