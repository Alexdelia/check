use std::sync::LazyLock;

use crate::guess::anchor::Anchor;
use crate::guess::line_message::is_telling;
use crate::guess::page::{Page, indent};
use crate::guess::resolver::Known;
use crate::matcher::{Matcher, group, number};

static CODE_FIRST: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^\s*(?P<code>[A-Z]{1,8}[0-9]{2,6}) (?P<rest>[0-9]+:[0-9]+ .+)$")
});
static CONTINUED: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"^\s{8,}\| (?P<text>\S.*)$"));
static NUMBER_FIRST: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\s+(?P<line>[0-9]+): (?P<text>\S.*)$"));
static TABLE_ROW: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^L:\s*(?P<line>[0-9]+) \| P:\s*(?P<column>[0-9]+) \| ",
		r"(?P<code>\w+) \| (?P<text>\S.*)$",
	))
});

#[derive(Clone, Copy, Debug)]
pub(crate) struct Header<'run> {
	pub indent: Option<usize>,
	pub is_used: bool,
	pub known: Known<'run>,
	pub mention: usize,
}

#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadedLine {
	pub column: Option<u32>,
	pub line: Option<u32>,
	pub message: String,
}

impl Header<'_> {
	fn owned(&self, line: &str) -> Option<HeadedLine> {
		if self.indent.is_none_or(|limit| indent(line) <= limit) {
			return None;
		}
		if let Some(captures) = NUMBER_FIRST.capture(line) {
			return Some(HeadedLine {
				line: number(&captures, "line"),
				message: group(&captures, "text")?.to_owned(),
				..HeadedLine::default()
			});
		}
		(is_telling(line) && Anchor::below_path(line).is_none()).then(|| HeadedLine {
			message: line.trim().to_owned(),
			..HeadedLine::default()
		})
	}

	pub(crate) fn read(&self, page: &Page<'_>, position: usize) -> Option<HeadedLine> {
		let line = page.line(position);
		let found = table_row(page, position)
			.or_else(|| self.owned(line))
			.or_else(|| below_path(line));
		if found.is_some() {
			let _: &str = page.mark(position);
		}
		found
	}
}

fn below_path(line: &str) -> Option<HeadedLine> {
	if let Some(captures) = CODE_FIRST.capture(line) {
		let found = below_path(group(&captures, "rest")?)?;
		return Some(HeadedLine {
			message: format!(
				"{code}: {message}",
				code = group(&captures, "code")?,
				message = found.message
			),
			..found
		});
	}
	let anchor = Anchor::below_path(line)?;
	let before = line.get(..anchor.start)?.trim();
	let after = line.get(anchor.end..)?.trim();
	Some(HeadedLine {
		column: anchor.column,
		line: anchor.line,
		message: [before, after].join(" ").trim().to_owned(),
	})
}

fn table_row(page: &Page<'_>, position: usize) -> Option<HeadedLine> {
	let captures = TABLE_ROW.capture(page.line(position))?;
	let mut message = format!(
		"{code}: {text}",
		code = group(&captures, "code")?,
		text = group(&captures, "text")?
	);
	for below in page.below(position) {
		let Some(more) = CONTINUED.capture(page.line(below)) else {
			break;
		};
		let _: &str = page.mark(below);
		message.push(' ');
		message.push_str(group(&more, "text").unwrap_or_default());
	}
	Some(HeadedLine {
		column: number(&captures, "column"),
		line: number(&captures, "line"),
		message,
	})
}
