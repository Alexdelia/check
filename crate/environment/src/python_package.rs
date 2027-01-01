use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;
use once::KeyEncoder;

use crate::content_text::content_text;

const BYTECODE_FOLDER: &str = "__pycache__";
const CONTENT_LIST: [&str; 2] = ["egg-link", "pth"];
const DOMAIN: &str = "python package";
const NAME_ONLY: &str = "";
const PYTHON: &[u8] = b"python";
const PYTHON_FOLDER_LIST: [&str; 2] = ["dist-packages", "site-packages"];
const RECORD_FOLDER: &str = "dist-info";
const RECORD_LIST: [&str; 2] = ["RECORD", "direct_url.json"];
const VERSION: u32 = 3;

static KNOWN: Mutex<Option<KnownText>> = Mutex::new(None);

struct KnownText {
	now: Timestamp,
	text_map: BTreeMap<PathBuf, String>,
}

pub(crate) fn fresh_library_text(library: &Path, _now: Timestamp) -> String {
	encoded(library)
}

pub(crate) fn library_text(library: &Path, now: Timestamp) -> String {
	let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
	let latest = known
		.take_if(|latest| latest.now == now)
		.unwrap_or_else(|| KnownText {
			now,
			text_map: BTreeMap::new(),
		});
	known
		.insert(latest)
		.text_map
		.entry(library.to_path_buf())
		.or_insert_with(|| encoded(library))
		.clone()
}

pub(crate) fn name_list(folder: &Path) -> Vec<OsString> {
	let mut name_list: Vec<OsString> = fs::read_dir(folder)
		.into_iter()
		.flatten()
		.filter_map(Result::ok)
		.map(|entry| entry.file_name())
		.collect();
	name_list.sort_unstable();
	name_list
}

pub(crate) fn package_map(library: &Path) -> BTreeMap<PathBuf, String> {
	package_folder_list(library)
		.iter()
		.flat_map(|folder| {
			name_list(folder)
				.into_iter()
				.filter(|name| name != BYTECODE_FOLDER)
				.map(|name| folder.join(name))
		})
		.map(|path| {
			let text = package_text(&path);
			(path, text)
		})
		.collect()
}

pub(crate) fn package_folder_list(library: &Path) -> Vec<PathBuf> {
	name_list(library)
		.iter()
		.filter(|name| name.as_bytes().starts_with(PYTHON))
		.flat_map(|version| PYTHON_FOLDER_LIST.map(|name| library.join(version).join(name)))
		.filter(|folder| folder.is_dir())
		.collect()
}

fn encoded(library: &Path) -> String {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	for (path, text) in package_map(library) {
		let inside = path.strip_prefix(library).unwrap_or(&path);
		encoder.push_byte_list(inside.as_os_str().as_bytes());
		encoder.push_text(&text);
	}
	encoder.key().to_string()
}

fn package_text(path: &Path) -> String {
	let Some(kind) = path.extension() else {
		return NAME_ONLY.to_owned();
	};
	if CONTENT_LIST.iter().any(|known| kind == *known) {
		return content_text(path);
	}
	if kind == RECORD_FOLDER {
		return RECORD_LIST
			.map(|record| content_text(&path.join(record)))
			.concat();
	}
	NAME_ONLY.to_owned()
}
