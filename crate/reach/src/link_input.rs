use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::plain_argument::joined;

const ARCHIVE_EXTENSION_LIST: [&str; 2] = ["a", "rlib"];
const SHARED_MARK: &[u8] = b".so";
const TOOLCHAIN_FOLDER_LIST: [&str; 2] = ["lib", "rustlib"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkInput {
	Archive(PathBuf),
	NameFile(PathBuf),
	Object(PathBuf),
	Shared(PathBuf),
	Toolchain(PathBuf),
}

pub(crate) fn input(path: PathBuf) -> LinkInput {
	let is_archive = path.extension().is_some_and(|extension| {
		ARCHIVE_EXTENSION_LIST
			.iter()
			.any(|known| extension == *known)
	});
	let name = path.file_name().map_or(&[][..], OsStr::as_bytes);
	if is_of_toolchain(&path) {
		LinkInput::Toolchain(path)
	} else if is_archive {
		LinkInput::Archive(path)
	} else if is_shared(name) {
		LinkInput::Shared(path)
	} else {
		LinkInput::Object(path)
	}
}

fn is_shared(name: &[u8]) -> bool {
	let is_mark = |part: &[u8]| part == SHARED_MARK;
	let version = name
		.windows(SHARED_MARK.len())
		.rposition(is_mark)
		.and_then(|start| name.get(start.checked_add(SHARED_MARK.len())?..));
	version.is_some_and(|rest| {
		rest.is_empty()
			|| rest.strip_prefix(b".").is_some_and(|number| {
				!number.is_empty()
					&& number
						.iter()
						.all(|byte| byte.is_ascii_digit() || *byte == b'.')
			})
	})
}

fn is_of_toolchain(path: &Path) -> bool {
	let part_list: Vec<&OsStr> = path.iter().collect();
	part_list.windows(TOOLCHAIN_FOLDER_LIST.len()).any(|pair| {
		pair.iter()
			.zip(TOOLCHAIN_FOLDER_LIST)
			.all(|(part, name)| *part == name)
	})
}

pub(crate) fn library_name_list(name: &[u8], is_static: bool) -> Vec<OsString> {
	name.strip_prefix(b":").map_or_else(
		|| {
			let shared = (!is_static).then(|| joined(&[b"lib", name, b".so"]));
			shared
				.into_iter()
				.chain([joined(&[b"lib", name, b".a"])])
				.collect()
		},
		|file| vec![joined(&[file])],
	)
}
