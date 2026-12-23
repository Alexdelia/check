use std::io;

use crate::answer::Answer;
use crate::argument::ArgumentKind;
use crate::byte_path::joined;
use crate::call::{Call, Outcome};
use crate::trace_text::unusable;

pub(crate) fn descriptor_path(call: &Call<'_>) -> Option<Vec<u8>> {
	call.argument_list
		.iter()
		.find(|argument| argument.is_descriptor())
		.map(|argument| argument.value.to_vec())
		.filter(|path| !path.is_empty())
}

pub(crate) fn path_list(call: &Call<'_>) -> io::Result<Vec<Vec<u8>>> {
	let is_inside_folder = call.mentions(b"RESOLVE_IN_ROOT");
	let mut list = Vec::new();
	let mut base: Option<&[u8]> = Some(b"");
	for argument in &call.argument_list {
		let value = argument.value.as_ref();
		match argument.kind {
			ArgumentKind::Descriptor | ArgumentKind::WorkingFolder => {
				base = Some(value).filter(|path| !path.is_empty());
			}
			ArgumentKind::CutText if call.outcome != Outcome::Failed(Answer::TooLong) => {
				return Err(unusable("a path is cut:", value));
			}
			ArgumentKind::CutText | ArgumentKind::Other => {}
			ArgumentKind::Text => {
				let folder = base.replace(b"");
				if !value.is_empty() {
					list.extend(path(folder, value, is_inside_folder));
				}
			}
		}
	}
	Ok(list)
}

fn path(folder: Option<&[u8]>, name: &[u8], is_inside_folder: bool) -> Option<Vec<u8>> {
	match name.strip_prefix(b"/") {
		Some(_) if !is_inside_folder => Some(name.to_vec()),
		Some(inner) => folder.map(|start| joined(start, inner)),
		None => folder.map(|start| joined(start, name)),
	}
}
