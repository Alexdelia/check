use std::sync::LazyLock;

use crate::matcher::{Matcher, group, number};
use crate::source_path::source_path;
use crate::{Finding, Severity};

const STATUS_LIST: &[&str] = &[
	"Adding",
	"Blocking",
	"Building",
	"Checking",
	"Compiling",
	"Dirty",
	"Doc-tests",
	"Documenting",
	"Downgrading",
	"Downloaded",
	"Downloading",
	"Executable",
	"Finished",
	"Fixed",
	"Fixing",
	"Fresh",
	"Generated",
	"Installing",
	"Locking",
	"Migrating",
	"Opening",
	"Packaged",
	"Packaging",
	"Removing",
	"Replacing",
	"Running",
	"Scraping",
	"Skipping",
	"Unchanged",
	"Unpacking",
	"Updating",
	"Vendoring",
	"Verifying",
	"Waiting",
];
const STATUS_WIDTH: usize = 12;

static HEADER: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^(?P<severity>[Ee]rror|[Ww]arning)(?:\[(?P<code>[^\]\s]+)\])?: (?P<message>.+)$")
});
static LINT_NAME: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(
		r"`#\[(?:deny|forbid|warn)\((?P<attribute>[\w:]+)\)\]`|`(?P<setting>\w+::\w+)` is set to",
	)
});
static LOCATION: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^\s*(?:-->|at)\s+(?P<path>.+?):(?P<line>[0-9]+)(?::(?P<column>[0-9]+))?$")
});
static SNIPPET: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\s*(?:[0-9]+\s*)?\||^\s*\.\.\.$"));

#[derive(Debug)]
pub(crate) struct Block<'text> {
	pub body: Vec<&'text str>,
	pub code: Option<&'text str>,
	pub message: &'text str,
	pub severity: Severity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Margin {
	Indented,
	None,
}

impl<'text> Block<'text> {
	fn code(&self) -> Option<&'text str> {
		self.code.or_else(|| {
			self.body.iter().find_map(|line| {
				let captures = LINT_NAME.capture(line)?;
				group(&captures, "attribute").or_else(|| group(&captures, "setting"))
			})
		})
	}

	pub(crate) fn finding(&self) -> Finding {
		let base = Finding {
			code: self.code().map(ToOwned::to_owned),
			detail: Some(self.help_list().join("\n")),
			severity: self.severity,
			..Finding::error(self.message)
		};
		match self.body.first().and_then(|line| LOCATION.capture(line)) {
			Some(captures) => Finding {
				column: number(&captures, "column"),
				line: number(&captures, "line"),
				path: group(&captures, "path").and_then(source_path),
				..base
			},
			None => base,
		}
	}

	fn help_list(&self) -> Vec<&'text str> {
		self.body
			.iter()
			.filter_map(|line| line.trim_start_matches([' ', '=']).strip_prefix("help: "))
			.collect()
	}

	pub(crate) fn is_located(&self) -> bool {
		self.body
			.first()
			.is_some_and(|line| LOCATION.capture(line).is_some())
	}

	fn read(line: &'text str, margin: Margin) -> Option<Self> {
		let header = match margin {
			Margin::Indented => line.strip_prefix("  ").unwrap_or(line),
			Margin::None => line,
		};
		let captures = HEADER.capture(header)?;
		Some(Self {
			body: Vec::new(),
			code: group(&captures, "code"),
			message: group(&captures, "message")?,
			severity: Severity::from_word(group(&captures, "severity")?)?,
		})
	}
}

pub(crate) fn block_list(text: &str, margin: Margin) -> Vec<Block<'_>> {
	let mut block_list = Vec::new();
	let mut open: Option<Block<'_>> = None;
	for line in text.lines() {
		match Block::read(line, margin) {
			Some(block) => block_list.extend(open.replace(block)),
			None if is_status(line) => block_list.extend(open.take()),
			None => {
				if let Some(block) = open.as_mut() {
					block.body.push(line);
				}
			}
		}
	}
	block_list.extend(open);
	block_list
}

pub(crate) fn is_snippet(line: &str) -> bool {
	SNIPPET.capture(line).is_some()
}

fn is_status(line: &str) -> bool {
	let verb = line.trim_start().split(' ').next().unwrap_or_default();
	let indent = line.len().saturating_sub(line.trim_start().len());
	indent.saturating_add(verb.len()) == STATUS_WIDTH && STATUS_LIST.contains(&verb)
}
