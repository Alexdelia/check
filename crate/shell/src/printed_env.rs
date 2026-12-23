use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

const ASSIGNMENT: u8 = b'=';
const END: u8 = 0;

pub(crate) fn printed_env(printed: &[u8]) -> BTreeMap<OsString, OsString> {
	printed
		.split(|byte| *byte == END)
		.filter_map(|entry| {
			let equal = entry.iter().position(|byte| *byte == ASSIGNMENT)?;
			let name = OsStr::from_bytes(entry.get(..equal)?);
			let value = OsStr::from_bytes(entry.get(equal.saturating_add(1)..)?);
			Some((name.to_owned(), value.to_owned()))
		})
		.collect()
}
