use std::str;

use capture::Captured;
use finding::plain_text;

const NAME_LIST: [&str; 2] = ["utf-8", "utf8"];

pub(crate) fn unread_encoding(content: &[u8], words: &Captured) -> Option<Captured> {
	if str::from_utf8(content).is_ok() {
		return None;
	}
	[&words.stderr, &words.stdout]
		.into_iter()
		.flat_map(|stream| {
			plain_text(stream)
				.lines()
				.map(str::to_owned)
				.collect::<Vec<_>>()
		})
		.find(|line| {
			let lower = line.to_ascii_lowercase();
			NAME_LIST.iter().any(|name| lower.contains(name))
		})
		.map(|line| Captured {
			code: words.code,
			stderr: line.trim().as_bytes().to_vec(),
			stdout: Vec::new(),
		})
}
