use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};

const LIBRARY_FOLDER_LIST: [&[u8]; 2] = [b"/lib", b"/lib64"];
const RUN_PATH_FLAG: &[u8] = b"-rpath ";
const SPACE: u8 = b' ';

pub(crate) fn without_output_search_path(
	flag_text: &OsStr,
	output_list: &[&OsStr],
) -> Option<OsString> {
	let flag_list: Vec<Vec<u8>> = output_list
		.iter()
		.filter(|output| !output.is_empty())
		.flat_map(|output| {
			LIBRARY_FOLDER_LIST.map(|library| [RUN_PATH_FLAG, output.as_bytes(), library].concat())
		})
		.collect();
	let mut kept = Vec::new();
	let mut rest = flag_text.as_bytes();
	while let Some(first) = rest.first() {
		let starts_flag = kept.last().is_none_or(|before| *before == SPACE);
		let found = flag_list
			.iter()
			.filter(|_| starts_flag)
			.find_map(|flag| after_flag(rest, flag));
		if let Some(after) = found {
			rest = after;
		} else {
			kept.push(*first);
			rest = rest.get(1..).unwrap_or_default();
		}
	}
	(!kept.trim_ascii().is_empty()).then(|| OsString::from_vec(kept))
}

fn after_flag<'text>(text: &'text [u8], flag: &[u8]) -> Option<&'text [u8]> {
	text.strip_prefix(flag)
		.filter(|after| after.first().is_none_or(|next| *next == SPACE))
}
