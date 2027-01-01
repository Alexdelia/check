use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use once::KeyEncoder;

use crate::linker_option::is_choice_of_input;
use crate::{Link, LinkInput, Undecided};

pub(crate) fn push_link(encoder: &mut KeyEncoder, link: &Link) -> Result<(), Undecided> {
	let argument_list: Vec<&[u8]> = link
		.argument_list
		.iter()
		.map(|argument| argument.as_bytes())
		.filter(|argument| !is_choice_of_input(argument))
		.collect();
	encoder.push_count(argument_list.len());
	for argument in argument_list {
		encoder.push_byte_list(argument);
	}
	for input in &link.input_list {
		let (LinkInput::NameFile(path) | LinkInput::Shared(path)) = input else {
			continue;
		};
		let content = link
			.content_map
			.get(path)
			.ok_or_else(|| Undecided::UnknownFile(path.display().to_string()))?;
		encoder.push_byte_list(path.file_name().map_or(&[], OsStr::as_bytes));
		encoder.push_key(content);
	}
	encoder.push_text("inputs");
	Ok(())
}
