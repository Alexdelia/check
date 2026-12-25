use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use once::KeyEncoder;
use setting::ROOT_PLACEHOLDER;

use crate::latest::Latest;

const DOMAIN: &str = "search path";
const VERSION: u32 = 1;

static LATEST: Latest<PathPart> = Latest::new();

pub(crate) struct PathPart {
	pub folder_list: Vec<PathBuf>,
	pub now: Timestamp,
	pub root: PathBuf,
	pub store_folder: PathBuf,
	pub text: String,
}

impl PathPart {
	pub(crate) fn shared(
		folder_list: &[PathBuf],
		now: Timestamp,
		root: &Path,
		store_folder: &Path,
	) -> Arc<Self> {
		LATEST.or_new(
			|known| {
				known.now == now
					&& known.root == root
					&& known.store_folder == store_folder
					&& known.folder_list == folder_list
			},
			|| Self {
				folder_list: folder_list.to_vec(),
				now,
				root: root.to_path_buf(),
				store_folder: store_folder.to_path_buf(),
				text: path_text(folder_list, root, store_folder),
			},
		)
	}
}

fn path_text(folder_list: &[PathBuf], root: &Path, store_folder: &Path) -> String {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	let mut given_set = BTreeSet::new();
	let mut real_set: BTreeSet<OsString> = BTreeSet::new();
	for folder in folder_list {
		if !given_set.insert(folder.as_os_str()) {
			continue;
		}
		let Some(real) = real_folder(folder, store_folder) else {
			continue;
		};
		let text = folder_text(folder, &real, root, store_folder);
		if real_set.insert(real.into_os_string()) {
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

fn is_direct(folder: &Path) -> bool {
	!folder
		.components()
		.any(|component| component == Component::ParentDir)
}

fn real_folder(folder: &Path, store_folder: &Path) -> Option<PathBuf> {
	let real = if folder.starts_with(store_folder) && is_direct(folder) {
		folder.to_path_buf()
	} else {
		fs::canonicalize(folder).ok()?
	};
	real.is_dir().then_some(real)
}
