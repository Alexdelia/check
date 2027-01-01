use std::sync::LazyLock;

use regex::Captures;

use crate::matcher::Matcher;

const LINE_WORD_LIST: [&str; 2] = ["line", "Line"];

static BEHIND: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r#"^["'`]?(?:"#,
		r"::?\[?(?P<line>[0-9]+)(?:[:.,] ?(?P<column>[0-9]+))?\]?(?:-[0-9:.]*[0-9])?",
		r"|\((?P<round>[0-9]+)(?:[,:] ?(?P<round_column>[0-9]+))?\)",
		r"|\[(?P<square>[0-9]+)(?:[,:] ?(?P<square_column>[0-9]+))?\]",
		r"| (?P<space>[0-9]+):(?P<space_column>[0-9]+)",
		r"|\|(?P<bar>[0-9]+)(?: col |\|)(?P<bar_column>[0-9]+)(?:\|[0-9]+)?\|?",
		r"|#L(?P<link>[0-9]+)",
		r"|: (?P<spaced>[0-9]+): ",
		r")",
	))
});
static HEAD: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^\s*(?:(?:Line|line) )?(?P<line>[0-9]+)(?::|, ?[Cc]ol(?:umn)?\.? )(?P<column>[0-9]+)(?:-[0-9:]*[0-9])?",
		r"|\((?:at )?(?P<round>[0-9]+):(?P<round_column>[0-9]+)\)",
	))
});
static LINE_WORDS: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"\b(?:Lines?|lines?) #?(?P<line>[0-9]+)",
		r"(?:(?:,| and)? (?:[Cc]ol|[Cc]olumn|[Cc]har|[Cc]haracter)\.? (?P<column>[0-9]+))?",
	))
});

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Anchor {
	pub column: Option<u32>,
	pub end: usize,
	pub line: Option<u32>,
	pub start: usize,
}

impl Anchor {
	pub(crate) fn behind(rest: &str) -> Option<Self> {
		if !rest.starts_with([':', '(', '[', ' ', '|', '#', '"', '\'', '`']) {
			return None;
		}
		Self::read(&BEHIND, rest)
	}

	pub(crate) fn below_path(line: &str) -> Option<Self> {
		if !line.contains(|character: char| character.is_ascii_digit()) {
			return None;
		}
		Self::read(&HEAD, line)
	}

	pub(crate) fn line_word(rest: &str) -> Option<Self> {
		if !LINE_WORD_LIST.iter().any(|word| rest.contains(word)) {
			return None;
		}
		Self::read(&LINE_WORDS, rest)
	}

	fn read(matcher: &Matcher, text: &str) -> Option<Self> {
		let captures = matcher.capture(text)?;
		let whole = captures.get(0)?;
		let end = captures
			.name("spaced")
			.map_or_else(|| whole.end(), |digits| digits.end());
		let is_cut = text
			.get(..end)?
			.ends_with(|last: char| last.is_ascii_digit())
			&& text.get(end..).is_some_and(goes_on);
		let line = first_number(
			&captures,
			&["line", "round", "square", "space", "bar", "link", "spaced"],
		);
		let column = first_number(
			&captures,
			&[
				"column",
				"round_column",
				"square_column",
				"space_column",
				"bar_column",
			],
		);
		(!is_cut && line.is_some()).then(|| Self {
			column: column.filter(|number| *number > 0),
			end,
			line: line.filter(|number| *number > 0),
			start: whole.start(),
		})
	}
}

fn first_number(captures: &Captures<'_>, name_list: &[&str]) -> Option<u32> {
	let digits = name_list.iter().find_map(|name| captures.name(name))?;
	digits.as_str().parse().ok()
}

fn goes_on(after: &str) -> bool {
	let mut rest = after.chars();
	match rest.next() {
		Some(':') => rest.next().is_some_and(|next| next.is_ascii_digit()),
		Some(next) => next.is_alphanumeric() || next == '_',
		None => false,
	}
}
