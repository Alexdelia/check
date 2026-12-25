use std::ops::BitOr as _;
use std::path::Path;

use crate::file_name::has_suffix;
use crate::line::line_list;
use crate::violation::Violation;

const BASE: &[u8] = b"||||||| ";
const END: &[u8] = b">>>>>>> ";
const MARKER_LEN: usize = 7;
const SEPARATOR: &[u8] = b"=======";
const START: &[u8] = b"<<<<<<< ";

#[derive(Clone, Copy, Eq, PartialEq)]
enum Marker {
	Base,
	End,
	Separator,
	Start,
}

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	if !has_candidate(content) {
		return Vec::new();
	}
	let marker_list: Vec<(u32, Marker)> = line_list(content)
		.filter_map(|line| Some((line.number, marker(line.body)?)))
		.collect();
	if has_suffix(path, ".md") && marker_list.iter().all(|entry| entry.1 == Marker::End) {
		return Vec::new();
	}
	conflict_line_list(&marker_list)
		.into_iter()
		.map(|line| Violation::on_line(line, "merge conflict marker"))
		.collect()
}

fn has_candidate(content: &[u8]) -> bool {
	content
		.iter()
		.zip(content.iter().skip(MARKER_LEN.saturating_sub(1)))
		.zip(content.iter().skip(1))
		.map(|((first, last), second)| {
			let repeated = u8::from(first == last) & u8::from(first == second);
			repeated & u8::from(matches!(*first, b'<' | b'>' | b'|'))
		})
		.fold(0, u8::bitor)
		!= 0
}

fn marker(body: &[u8]) -> Option<Marker> {
	match *body.first()? {
		b'<' => body.starts_with(START).then_some(Marker::Start),
		b'=' => (body == SEPARATOR).then_some(Marker::Separator),
		b'>' => body.starts_with(END).then_some(Marker::End),
		b'|' => body.starts_with(BASE).then_some(Marker::Base),
		_ => None,
	}
}

fn conflict_line_list(marker_list: &[(u32, Marker)]) -> Vec<u32> {
	let mut line_list = Vec::new();
	let mut opened = false;
	let mut separator_list = Vec::new();
	for &(line, marker) in marker_list {
		match marker {
			Marker::Base | Marker::Start => {
				opened = true;
				line_list.push(line);
			}
			Marker::End => {
				line_list.append(&mut separator_list);
				opened = false;
				line_list.push(line);
			}
			Marker::Separator if opened => separator_list.push(line),
			Marker::Separator => {}
		}
	}
	line_list.sort_unstable();
	line_list
}
