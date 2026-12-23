use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::str;

pub(crate) const STORE: &str = "/nix/store";

pub(crate) fn is_present(store_path: &str) -> bool {
	fs::symlink_metadata(store_path).is_ok()
}

pub(crate) fn store_path_list(value: &OsStr, store: &Path) -> Vec<String> {
	let prefix = [store.as_os_str().as_bytes(), b"/"].concat();
	let byte_list = value.as_bytes();
	byte_list
		.windows(prefix.len())
		.enumerate()
		.filter(|&(_, window)| window == prefix)
		.filter_map(|(start, _)| {
			let from = byte_list.get(start..)?;
			let name_length = from
				.get(prefix.len()..)?
				.iter()
				.take_while(|byte| is_store_name_byte(**byte))
				.count();
			let path = from.get(..prefix.len().saturating_add(name_length))?;
			(name_length > 0).then(|| str::from_utf8(path).ok().map(str::to_owned))?
		})
		.collect()
}

const fn is_store_name_byte(byte: u8) -> bool {
	byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.' | b'_' | b'?' | b'=')
}
