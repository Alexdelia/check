use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _, fchown};
use std::path::Path;
use std::process;

use tempfile::{Builder, NamedTempFile, TempPath};
use tree::{DRAFT_RANDOM_LENGTH, DraftLedger, DraftPage, HELD_DRAFT_SUFFIX, draft_prefix};

use crate::plain_file::is_same_file;

const PRIVATE_MODE: u32 = 0o600;

pub(crate) fn draft(folder: &Path, content: &[u8], page: &DraftPage) -> io::Result<TempPath> {
	let mut draft = Builder::new()
		.prefix(&draft_prefix(process::id()))
		.rand_bytes(DRAFT_RANDOM_LENGTH)
		.make_in(folder, |place| {
			page.add(place)?;
			OpenOptions::new()
				.create_new(true)
				.mode(PRIVATE_MODE)
				.write(true)
				.open(place)
		})?;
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

pub(crate) fn has_other_name(folder: &Path, original: &Metadata, ledger: &DraftLedger) -> bool {
	let other_count = original.nlink().saturating_sub(1);
	if other_count == 0 {
		return false;
	}
	let listed_set = ledger.listed_set();
	let held_count = listed_set
		.iter()
		.filter(|draft| draft.parent() == Some(folder))
		.filter(|draft| {
			fs::symlink_metadata(draft).is_ok_and(|metadata| is_same_file(&metadata, original))
		})
		.count();
	u64::try_from(held_count).is_ok_and(|count| count < other_count)
}

pub(crate) fn held(target: &Path, folder: &Path, page: &DraftPage) -> io::Result<TempPath> {
	Builder::new()
		.prefix(&draft_prefix(process::id()))
		.rand_bytes(DRAFT_RANDOM_LENGTH)
		.suffix(HELD_DRAFT_SUFFIX)
		.make_in(folder, |place| {
			page.add(place)?;
			fs::hard_link(target, place)
		})
		.map(NamedTempFile::into_temp_path)
}

pub(crate) fn verify_writable(target: &Path) -> io::Result<()> {
	OpenOptions::new().write(true).open(target).map(drop)
}
