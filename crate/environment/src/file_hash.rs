use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use jiff::{SignedDuration, Timestamp};
use once::{ContentHash, Key, KeyEncoder};

use crate::memo::Memo;

const DOMAIN: &str = "program file";
const SETTLED_AFTER: SignedDuration = SignedDuration::from_secs(1);
const VERSION: u32 = 1;

pub(crate) fn file_hash(memo: Memo<'_>, path: &Path) -> io::Result<String> {
	match File::open(path) {
		Ok(file) => {
			let key = identity(&file.metadata()?, memo.now);
			memo.kept(&key, || {
				ContentHash::of_reader(file).map(|hash| hash.to_string())
			})
		}
		Err(error) if error.kind() == ErrorKind::PermissionDenied => {
			fs::metadata(path).map(|metadata| identity(&metadata, memo.now).to_string())
		}
		Err(error) => Err(error),
	}
}

pub(crate) fn identity(metadata: &Metadata, now: Timestamp) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_text(&format!(
		"{device} {inode} {size} {modified}.{modified_part} {changed}.{changed_part}",
		changed = metadata.ctime(),
		changed_part = metadata.ctime_nsec(),
		device = metadata.dev(),
		inode = metadata.ino(),
		modified = metadata.mtime(),
		modified_part = metadata.mtime_nsec(),
		size = metadata.size(),
	));
	if !is_settled(metadata, now) {
		encoder.push_text(&now.to_string());
	}
	encoder.key()
}

fn is_settled(metadata: &Metadata, now: Timestamp) -> bool {
	Timestamp::from_second(metadata.ctime().saturating_add(1))
		.and_then(|changed| changed.checked_add(SETTLED_AFTER))
		.is_ok_and(|settled| settled <= now)
}
