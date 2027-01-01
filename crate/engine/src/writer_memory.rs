use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use verdict::VerdictStore;

const DOMAIN: &str = "writer";
const FOLDER: &str = "folder";
const REPLACED: &str = "replaced";
const VERSION: u32 = 2;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct WriterMemory {
	pub folder_set: BTreeSet<PathBuf>,
	pub replaced_set: BTreeSet<PathBuf>,
}

impl WriterMemory {
	pub(crate) fn keep(&self, store: &VerdictStore, identity: &Key) -> io::Result<()> {
		store.keep_path_set(&key(identity, FOLDER), &self.folder_set)?;
		store.keep_path_set(&key(identity, REPLACED), &self.replaced_set)
	}

	pub(crate) fn read(store: &VerdictStore, identity: &Key, now: Timestamp) -> io::Result<Self> {
		let path_set = |part: &str| -> io::Result<BTreeSet<PathBuf>> {
			Ok(store
				.path_set(&key(identity, part), now)?
				.unwrap_or_default())
		};
		Ok(Self {
			folder_set: path_set(FOLDER)?,
			replaced_set: path_set(REPLACED)?,
		})
	}
}

fn key(identity: &Key, part: &str) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_key(identity);
	encoder.push_text(part);
	encoder.key()
}
