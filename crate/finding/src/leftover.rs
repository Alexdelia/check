use std::sync::LazyLock;

use regex::Regex;

use crate::byte_text::readable;
use crate::document::{Span, span_iter};
use crate::document_gap::{Stream, document_gap};
use crate::matcher::{Matcher, number};
use crate::tool::{self, Output};
use crate::{Finding, Parser, Severity, ToolText};

static SUMMARY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?:Found )?(?P<count>[0-9]+) (?:error|finding|issue|problem|violation)s?(?: found)?",
		r"(?: in [0-9]+ files?)?(?: \(checked [0-9]+ source files?\))?[.:]?$",
		r"|^(?P<error>[0-9]+) errors?, [0-9]+ warnings?(?:, [0-9]+ [a-z]+)?$",
	))
});

const EMPTY_LIST: &str = "[]";

type LineReader<'parser> = Box<dyn Fn(&str) -> Option<Finding> + 'parser>;

#[derive(Default)]
struct Tally {
	error: u32,
	told: u32,
}

impl Tally {
	fn add(&mut self, finding: &Finding) {
		if finding.severity != Severity::Info {
			self.told = self.told.saturating_add(1);
		}
		if finding.severity == Severity::Error {
			self.error = self.error.saturating_add(1);
		}
	}

	fn is_summed_up(&self, line: &str) -> bool {
		SUMMARY.capture(line).is_some_and(|captures| {
			let told = number(&captures, "count");
			told.is_some_and(|count| count == self.told || count == self.error)
				|| number(&captures, "error") == Some(self.error)
		})
	}
}

fn gap(parser: &Parser, text: &str, stream: Stream) -> Option<String> {
	span_iter(text).find_map(|span| match span {
		Span::Document(document) => document_gap(parser, document, stream),
		Span::Text(between) => line_iter(between)
			.find(|line| *line != EMPTY_LIST)
			.map(str::to_owned),
	})
}

#[must_use]
pub fn leftover(parser: &Parser, text: &ToolText) -> Option<String> {
	let output = text.output();
	let line = line_reader(parser).map_or_else(
		|| {
			gap(parser, output.stdout, Stream::Stdout)
				.or_else(|| gap(parser, output.stderr, Stream::Stderr))
		},
		|read| line_leftover(parser, output, &read).map(str::to_owned),
	);
	line.as_deref().map(readable)
}

fn line_iter(text: &str) -> impl Iterator<Item = &str> {
	text.lines().map(str::trim).filter(|line| !line.is_empty())
}

fn line_leftover<'text>(
	parser: &Parser,
	output: Output<'text>,
	read: &LineReader<'_>,
) -> Option<&'text str> {
	let mut tally = Tally::default();
	let mut unread_list = Vec::new();
	for (text, is_read) in [
		(output.stdout, true),
		(output.stderr, *parser != Parser::PathList),
	] {
		for line in text.lines().filter(|line| !line.trim().is_empty()) {
			match read(line).filter(|_| is_read) {
				Some(finding) => tally.add(&finding),
				None => unread_list.push(line.trim()),
			}
		}
	}
	unread_list
		.into_iter()
		.find(|line| !tally.is_summed_up(line))
}

fn line_reader(parser: &Parser) -> Option<LineReader<'_>> {
	Some(match parser {
		Parser::Gcc => Box::new(tool::gcc::line_finding),
		Parser::Github => Box::new(tool::github::line_finding),
		Parser::PathList => Box::new(tool::path_list::line_finding),
		Parser::Pattern(pattern) => {
			let regex = Regex::new(pattern).ok()?;
			Box::new(move |line| tool::pattern::line_finding(&regex, line))
		}
		Parser::Biome
		| Parser::Cargo
		| Parser::CargoDeny
		| Parser::CargoMachete
		| Parser::CargoOutdated
		| Parser::Deadnix
		| Parser::Doctest
		| Parser::Gitleaks
		| Parser::Guess
		| Parser::Hadolint
		| Parser::Json
		| Parser::Raw
		| Parser::Ruff
		| Parser::Rustfmt
		| Parser::Sarif
		| Parser::Shellcheck
		| Parser::Statix
		| Parser::Tap
		| Parser::Typos => return None,
	})
}
