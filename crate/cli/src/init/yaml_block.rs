#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct BlockHeader {
	pub ends_line: bool,
	pub folds: bool,
}

impl BlockHeader {
	pub(super) fn of(text: &str) -> Option<Self> {
		let mark = text.split_once(" #").map_or(text, |(mark, _)| mark);
		let (folds, ends_line) = match mark.trim_end() {
			"|" | "|+" => (false, true),
			"|-" => (false, false),
			">" | ">+" => (true, true),
			">-" => (true, false),
			_ => return None,
		};
		Some(Self { ends_line, folds })
	}

	fn separator(self, before: &str, line: &str) -> &'static str {
		let is_deeper = before.starts_with(' ') || line.starts_with(' ');
		if !self.folds || line.is_empty() || (is_deeper && !before.is_empty()) {
			"\n"
		} else if before.is_empty() {
			""
		} else {
			" "
		}
	}

	pub(super) fn text(self, body: &[&str]) -> String {
		let is_filled = |line: &&&str| !line.trim().is_empty();
		let indent = body
			.iter()
			.find(is_filled)
			.map_or(0, |line| indent_of(line));
		let mut text = String::new();
		let mut before = None;
		for line in body {
			let own = line.get(indent.min(indent_of(line))..).unwrap_or_default();
			if let Some(known) = before {
				text.push_str(self.separator(known, own));
			}
			text.push_str(own);
			before = Some(own);
		}
		text.truncate(text.trim_end_matches('\n').len());
		if self.ends_line && !text.is_empty() {
			text.push('\n');
		}
		text
	}
}

pub(super) fn indent_of(line: &str) -> usize {
	line.chars().take_while(|letter| *letter == ' ').count()
}
