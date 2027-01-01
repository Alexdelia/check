use crate::byte_text;
use crate::guess::anchor::Anchor;
use crate::guess::place_message::PlaceText;
use crate::guess::resolver::Known;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame<'run> {
	pub anchor: Anchor,
	pub known: Known<'run>,
}

pub(crate) struct Block<'run, 'text> {
	pub end: usize,
	pub place: Option<(Frame<'run>, PlaceText<'text>)>,
}

impl<'run, 'text> Block<'run, 'text> {
	pub(crate) const fn silent(end: usize) -> Self {
		Self { end, place: None }
	}

	pub(crate) fn told(
		end: usize,
		frame_list: &[Frame<'run>],
		message: &'text str,
		detail_list: &[&str],
	) -> Self {
		let place = frame_list.split_first().map(|(first, rest)| {
			let from_list: Vec<String> = rest
				.iter()
				.map(|frame| {
					let line = frame.anchor.line.unwrap_or_default();
					let path = byte_text::readable(frame.known.path);
					format!("from {path}:{line}")
				})
				.collect();
			let line_list: Vec<&str> = detail_list
				.iter()
				.copied()
				.chain(from_list.iter().map(String::as_str))
				.collect();
			(*first, PlaceText::of(message).detailed(&line_list))
		});
		Self { end, place }
	}
}
