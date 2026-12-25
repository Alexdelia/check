use std::ffi::OsString;
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Component, Path, PathBuf};

const HERE: &str = ".";
const OPTION_SIGN: &[u8] = b"-";

pub(crate) fn file_argument(directory: &Path, file: &Path) -> OsString {
	let path = seen_from(directory, file);
	if path.as_os_str().is_empty() {
		return OsString::from(HERE);
	}
	if path.as_os_str().as_bytes().starts_with(OPTION_SIGN) {
		Path::new(HERE).join(path).into_os_string()
	} else {
		path.into_os_string()
	}
}

fn named_part_list(path: &Path) -> Vec<Component<'_>> {
	path.components()
		.filter(|component| *component != Component::CurDir)
		.collect()
}

fn seen_from(directory: &Path, file: &Path) -> PathBuf {
	let directory_part_list = named_part_list(directory);
	let file_part_list = named_part_list(file);
	let shared = directory_part_list
		.iter()
		.zip(&file_part_list)
		.take_while(|(left, right)| left == right)
		.count();
	iter::repeat_n(
		Component::ParentDir,
		directory_part_list.len().saturating_sub(shared),
	)
	.chain(file_part_list.into_iter().skip(shared))
	.collect()
}
