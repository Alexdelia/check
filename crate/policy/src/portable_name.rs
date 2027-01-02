use std::ffi::OsStr;
use std::path::Path;

use crate::file_state::FileState;
use crate::violation::Violation;

const DEVICE_LIST: [&str; 4] = ["AUX", "CON", "NUL", "PRN"];
const DRIVE_LETTER_LIST: [&str; 2] = ["COM", "LPT"];
const PORT_LIST: [&str; 13] = [
	"0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "\u{b9}", "\u{b2}", "\u{b3}",
];
const REFUSED_LETTER_LIST: [char; 8] = ['"', '*', ':', '<', '>', '?', '\\', '|'];

#[must_use]
pub fn folded_name(path: &Path) -> Vec<u8> {
	let bytes = path.as_os_str().as_encoded_bytes();
	str::from_utf8(bytes).map_or_else(
		|_| bytes.to_ascii_lowercase(),
		|name| name.to_lowercase().into_bytes(),
	)
}

pub(crate) fn judge(path: &Path, state: &FileState) -> Vec<Violation> {
	let clash = state.twin.as_ref().map(|twin| {
		Violation::on_file(format!(
			"differs from `{twin}` only by upper and lower case",
			twin = twin.display()
		))
	});
	clash
		.into_iter()
		.chain(path.iter().find_map(refusal).map(Violation::on_file))
		.collect()
}

fn is_device(name: &str) -> bool {
	let stem = name
		.split('.')
		.next()
		.unwrap_or(name)
		.trim_end()
		.to_uppercase();
	DEVICE_LIST.contains(&stem.as_str())
		|| DRIVE_LETTER_LIST.iter().any(|start| {
			stem.strip_prefix(start)
				.is_some_and(|port| PORT_LIST.contains(&port))
		})
}

fn refusal(component: &OsStr) -> Option<String> {
	let name = component.to_string_lossy();
	let shown = name.escape_debug();
	if let Some(letter) = name
		.chars()
		.find(|letter| letter.is_ascii_control() || REFUSED_LETTER_LIST.contains(letter))
	{
		let refused = letter.escape_debug();
		return Some(format!(
			"Windows takes no `{refused}` in the name `{shown}`"
		));
	}
	if name.ends_with(['.', ' ']) {
		return Some(format!(
			"Windows takes no dot or space at the end of the name `{shown}`"
		));
	}
	is_device(&name).then(|| format!("Windows keeps the name `{shown}` for a device"))
}
