use std::sync::LazyLock;

use crate::Finding;
use crate::matcher::{Matcher, group, number};
use crate::source_path::source_path;

const FOREIGN: &str = "//";

static FILE_KEY: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r#"^\s*file:\s*["']?(?P<path>[^"']+?)["']?\s*$"#));
static LINE_KEY: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r#"^\s*line:\s*["']?(?P<line>[0-9]+)["']?\s*$"#));
static PLACE_LIST: LazyLock<[Matcher; 3]> = LazyLock::new(|| {
	[
		Matcher::new(r"\bat (?P<path>\S(?:.*?\S)?) line (?P<line>[0-9]+)\.?\s*$"),
		Matcher::new(r"(?:^|\s)(?P<path>[^\s:]+): line (?P<line>[0-9]+):"),
		Matcher::new(concat!(
			r#"(?:^|[\s("'\[=])(?P<path>[^\s:"'(\[]*(?:/|\.[A-Za-z])[^\s:"'(\[]*)"#,
			r":(?P<line>[0-9]+)(?::(?P<column>[0-9]+))?",
		)),
	]
});
static TEST_FILE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"\bin (?:test file|specfile) (?P<path>.+), line (?P<line>[0-9]+)",
		r"(?:, [^()]*)?\)?,?$",
	))
});
static OTHER_FILE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"\bin file (?P<path>.+), line (?P<line>[0-9]+)\)?,?$"));

pub(crate) fn placed(finding: Finding, text: &str) -> Finding {
	let found = last(text, &TEST_FILE)
		.or_else(|| last(text, &OTHER_FILE))
		.or_else(|| keyed(text))
		.or_else(|| {
			text.lines()
				.find_map(|line| PLACE_LIST.iter().find_map(|matcher| place(matcher, line)))
		});
	match found {
		Some(place) => Finding {
			column: place.column,
			line: place.line,
			path: place.path,
			..finding
		},
		None => finding,
	}
}

fn keyed(text: &str) -> Option<Finding> {
	let value = |matcher: &Matcher, name: &str| {
		text.lines().find_map(|line| {
			let captures = matcher.capture(line)?;
			group(&captures, name).map(ToOwned::to_owned)
		})
	};
	let path = value(&FILE_KEY, "path")?;
	let line = value(&LINE_KEY, "line")?.parse().ok()?;
	Some(Finding {
		line: Some(line),
		path: source_path(&path),
		..Finding::default()
	})
}

fn last(text: &str, matcher: &Matcher) -> Option<Finding> {
	text.lines()
		.filter_map(|line| place(matcher, line))
		.next_back()
}

fn place(matcher: &Matcher, line: &str) -> Option<Finding> {
	let captures = matcher.capture(line)?;
	let path = group(&captures, "path").filter(|path| !path.starts_with(FOREIGN))?;
	Some(Finding {
		column: number(&captures, "column"),
		line: number(&captures, "line"),
		path: source_path(path),
		..Finding::default()
	})
}
