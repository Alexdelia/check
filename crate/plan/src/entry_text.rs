use tree::{Entry, EntryKind};

const HEX_RADIX: u32 = 16;

pub(crate) fn entry_text(entry: &Entry) -> String {
	let mut text = String::from(match entry.kind {
		EntryKind::Executable => "executable ",
		EntryKind::File => "",
		EntryKind::Submodule => "submodule ",
		EntryKind::Symlink => "symlink ",
	});
	text.extend(
		entry
			.id
			.as_bytes()
			.iter()
			.flat_map(|byte| [byte >> 4_u32, byte & 0xF])
			.filter_map(|digit| char::from_digit(u32::from(digit), HEX_RADIX)),
	);
	text
}
