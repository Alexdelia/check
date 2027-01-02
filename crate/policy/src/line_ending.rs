use std::path::Path;

use crate::file_state::FileState;
use crate::line::line_list;
use crate::text_content::is_line_text;
use crate::violation::Violation;

const CARRIAGE_RETURN: u8 = b'\r';
const CARRIAGE_RETURN_NEWLINE: &[u8] = b"\r\n";
const NEWLINE: &[u8] = b"\n";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineEnding {
	CarriageReturnNewline,
	Newline,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GivenEnding {
	Attribute(LineEnding),
	Key(LineEnding),
	#[default]
	None,
}

#[derive(Debug)]
struct Census {
	carriage_return_newline: usize,
	first_line: [Option<u32>; 2],
	newline: usize,
}

impl GivenEnding {
	pub(crate) const fn of(key: Option<LineEnding>, state: &FileState) -> Self {
		match (state.ending, key) {
			(Some(ending), _) => Self::Attribute(ending),
			(None, Some(ending)) => Self::Key(ending),
			(None, None) => Self::None,
		}
	}

	fn reason(self, wanted: LineEnding, count: usize) -> String {
		let name = wanted.name();
		match self {
			Self::Attribute(_) => format!("its git attribute says {name}"),
			Self::Key(_) => format!("`ending` is {name}"),
			Self::None => format!("{count} with {name}"),
		}
	}
}

impl LineEnding {
	const fn bytes(self) -> &'static [u8] {
		match self {
			Self::CarriageReturnNewline => CARRIAGE_RETURN_NEWLINE,
			Self::Newline => NEWLINE,
		}
	}

	#[must_use]
	pub const fn name(self) -> &'static str {
		match self {
			Self::CarriageReturnNewline => "crlf",
			Self::Newline => "lf",
		}
	}

	const fn of(terminator: &[u8]) -> Option<Self> {
		match terminator {
			CARRIAGE_RETURN_NEWLINE => Some(Self::CarriageReturnNewline),
			NEWLINE => Some(Self::Newline),
			_ => None,
		}
	}

	const fn other(self) -> Self {
		match self {
			Self::CarriageReturnNewline => Self::Newline,
			Self::Newline => Self::CarriageReturnNewline,
		}
	}
}

impl Census {
	const fn is_mixed(&self) -> bool {
		self.carriage_return_newline > 0 && self.newline > 0
	}

	const fn most(&self) -> LineEnding {
		if self.carriage_return_newline > self.newline {
			LineEnding::CarriageReturnNewline
		} else {
			LineEnding::Newline
		}
	}

	fn of(content: &[u8]) -> Self {
		let mut census = Self {
			carriage_return_newline: 0,
			first_line: [None; 2],
			newline: 0,
		};
		for line in line_list(content) {
			let [first_long, first_short] = &mut census.first_line;
			match LineEnding::of(line.terminator) {
				Some(LineEnding::CarriageReturnNewline) => {
					census.carriage_return_newline =
						census.carriage_return_newline.saturating_add(1);
					let _: &mut u32 = first_long.get_or_insert(line.number);
				}
				Some(LineEnding::Newline) => {
					census.newline = census.newline.saturating_add(1);
					let _: &mut u32 = first_short.get_or_insert(line.number);
				}
				None => {}
			}
		}
		census
	}

	const fn seen(&self, ending: LineEnding) -> (usize, Option<u32>) {
		let [first_long, first_short] = self.first_line;
		match ending {
			LineEnding::CarriageReturnNewline => (self.carriage_return_newline, first_long),
			LineEnding::Newline => (self.newline, first_short),
		}
	}
}

pub(crate) fn judge(path: &Path, content: &[u8], given: GivenEnding) -> Vec<Violation> {
	if !is_line_text(path, content) {
		return Vec::new();
	}
	let census = Census::of(content);
	let Some(wanted) = wanted(&census, given) else {
		return Vec::new();
	};
	let wrong = wanted.other();
	let (count, line) = census.seen(wrong);
	let noun = if count == 1 { "line ends" } else { "lines end" };
	let reason = given.reason(wanted, census.seen(wanted).0);
	line.map(|first| {
		Violation::on_line(
			first,
			format!(
				"{count} {noun} with {wrong}, {reason}",
				wrong = wrong.name()
			),
		)
	})
	.into_iter()
	.collect()
}

pub(crate) fn repair(path: &Path, content: &[u8], given: GivenEnding) -> Option<Vec<u8>> {
	if !is_line_text(path, content) {
		return None;
	}
	let wanted = wanted(&Census::of(content), given)?;
	let mut repaired = Vec::with_capacity(content.len());
	for line in line_list(content) {
		if LineEnding::of(line.terminator) == Some(wanted.other()) {
			repaired.extend_from_slice(body(line.body, wanted));
			repaired.extend_from_slice(wanted.bytes());
		} else {
			repaired.extend_from_slice(line.body);
			repaired.extend_from_slice(line.terminator);
		}
	}
	(repaired != content).then_some(repaired)
}

fn body(text: &[u8], wanted: LineEnding) -> &[u8] {
	if wanted == LineEnding::CarriageReturnNewline {
		return text;
	}
	let end = text
		.iter()
		.rposition(|byte| *byte != CARRIAGE_RETURN)
		.map_or(0, |last| last.saturating_add(1));
	text.get(..end).unwrap_or(text)
}

fn wanted(census: &Census, given: GivenEnding) -> Option<LineEnding> {
	match given {
		GivenEnding::None => census.is_mixed().then(|| census.most()),
		GivenEnding::Attribute(ending @ LineEnding::CarriageReturnNewline) => {
			census.is_mixed().then_some(ending)
		}
		GivenEnding::Attribute(ending) | GivenEnding::Key(ending) => {
			(census.seen(ending.other()).0 > 0).then_some(ending)
		}
	}
}
