use std::collections::BTreeSet;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::KeyEncoder;
use setting::ROOT_PLACEHOLDER;

const DOMAIN: &str = "search path";
const VERSION: u32 = 1;

pub(crate) fn path_part(folder_list: &[PathBuf], root: &Path, store_folder: &Path) -> String {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	let mut seen_set = BTreeSet::new();
	for folder in folder_list {
		let Ok(real) = fs::canonicalize(folder) else {
			continue;
		};
		let text = folder_text(folder, &real, root, store_folder);
		if seen_set.insert(real) {
			encoder.push_byte_list(text.as_os_str().as_bytes());
		}
	}
	encoder.key().to_string()
}

fn folder_text(folder: &Path, real: &Path, root: &Path, store_folder: &Path) -> PathBuf {
	if real.starts_with(store_folder) {
		return real.to_path_buf();
	}
	folder.strip_prefix(root).map_or_else(
		|_| folder.to_path_buf(),
		|inside| Path::new(ROOT_PLACEHOLDER).join(inside),
	)
}
