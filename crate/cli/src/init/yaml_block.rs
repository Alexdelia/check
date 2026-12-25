const ITEM_START: &str = "- ";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct BlockHeader<'line> {
	pub ends_line: bool,
	pub folds: bool,
	pub parent_indent: usize,
	pub start: &'line str,
}

impl<'line> BlockHeader<'line> {
	pub(super) fn holds(&self, line: &str) -> bool {
		line.trim().is_empty() || indent_of(line) > self.parent_indent
	}

	pub(super) fn of(text: &'line str, indent: usize) -> Option<Self> {
		let (start, mark) = text.rsplit_once(' ')?;
		let (folds, ends_line) = match mark {
			"|" => (false, true),
			"|-" => (false, false),
			">" => (true, true),
			">-" => (true, false),
			_ => return None,
		};
		let key = start.trim_start_matches(ITEM_START);
		if key != "-" && !key.ends_with(':') {
			return None;
		}
		let before_key = start.chars().count().saturating_sub(key.chars().count());
		Some(Self {
			ends_line,
			folds,
			parent_indent: indent.saturating_add(before_key),
			start,
		})
	}

	fn separator(&self, before: &str, line: &str) -> &'static str {
		let is_deeper = before.starts_with(' ') || line.starts_with(' ');
		if !self.folds || line.is_empty() || (is_deeper && !before.is_empty()) {
			"\n"
		} else if before.is_empty() {
			""
		} else {
			" "
		}
	}

	pub(super) fn text(&self, body: &[&str]) -> String {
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
