use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

const SLASH: &[u8] = b"/";

pub(crate) fn other_spelling(name: &str, value: &OsStr) -> OsString {
	let byte_list = value.as_bytes();
	if byte_list.starts_with(SLASH) {
		return OsString::from_vec([SLASH, byte_list].concat());
	}
	let ending: &[u8] = match name {
		"ALL_PROXY" | "HTTPS_PROXY" | "all_proxy" | "ftp_proxy" | "http_proxy" | "https_proxy" => {
			SLASH
		}
		"NIX_CONFIG" => b"\n",
		"NIX_REMOTE" if byte_list.contains(&b'?') => b"&",
		"NIX_REMOTE" => b"?",
		"NIX_SSHOPTS" => b" ",
		"NO_PROXY" | "no_proxy" => b",",
		_ => b"",
	};
	OsString::from_vec([byte_list, ending].concat())
}

pub(crate) fn path_spelling_list(path: &Path) -> Vec<PathBuf> {
	let given = tidy_path(path);
	let real = fs::canonicalize(path).ok().filter(|real| *real != given);
	[Some(given), real]
		.into_iter()
		.flatten()
		.filter(|spelling| spelling.parent().is_some())
		.collect()
}

pub(crate) fn plain_spelling(name: &OsStr, spelled: &OsStr) -> OsString {
	let byte_list = spelled.as_bytes();
	let name_text = name.to_string_lossy();
	[
		byte_list.split_first().map(|(_, rest)| rest),
		byte_list.split_last().map(|(_, rest)| rest),
	]
	.into_iter()
	.flatten()
	.map(OsStr::from_bytes)
	.find(|plain| other_spelling(&name_text, plain) == spelled)
	.unwrap_or(spelled)
	.to_owned()
}

pub(crate) fn tidy_path(path: &Path) -> PathBuf {
	path.components().collect()
}
