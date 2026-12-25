use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::KeyEncoder;

const DOMAIN: &str = "python package";
const NODE_FOLDER: &str = "node_modules";
const NODE_MANIFEST: &str = "package.json";
const PYTHON: &[u8] = b"python";
const PYTHON_FOLDER_LIST: [&str; 2] = ["dist-packages", "site-packages"];
const VERSION: u32 = 1;

fn name_list(folder: &Path) -> Vec<OsString> {
	let mut name_list: Vec<OsString> = fs::read_dir(folder)
		.into_iter()
		.flatten()
		.filter_map(Result::ok)
		.map(|entry| entry.file_name())
		.collect();
	name_list.sort_unstable();
	name_list
}

pub(crate) fn node_manifest(real: &Path) -> Option<PathBuf> {
	real.ancestors()
		.skip(1)
		.take_while(|folder| folder.iter().any(|name| name == NODE_FOLDER))
		.map(|folder| folder.join(NODE_MANIFEST))
		.find(|path| path.is_file())
}

pub(crate) fn python_text(first_line: &[u8], real: &Path) -> Option<String> {
	let is_python = first_line
		.windows(PYTHON.len())
		.any(|window| window == PYTHON);
	let library = real.ancestors().nth(2)?.join("lib");
	if !is_python {
		return None;
	}
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	for version in name_list(&library)
		.iter()
		.filter(|name| name.as_bytes().starts_with(PYTHON))
	{
		encoder.push_byte_list(version.as_bytes());
		for package in PYTHON_FOLDER_LIST
			.iter()
			.flat_map(|name| name_list(&library.join(version).join(OsStr::new(name))))
		{
			encoder.push_byte_list(package.as_bytes());
		}
	}
	Some(encoder.key().to_string())
}
