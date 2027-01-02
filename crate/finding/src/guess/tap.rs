use std::sync::LazyLock;

use crate::Finding;
use crate::guess::file_search::hit_list;
use crate::guess::page::{Page, indent};
use crate::guess::placed_hit::placed;
use crate::guess::resolver::{Known, Resolver};
use crate::matcher::{Matcher, group};
use crate::tool::tap_line::without_failed_mark;

const DOCUMENT_START: &str = "---";
const REMARK: &[char] = &['#', ' ', '\t'];
const TEST_FILE_LIST: [&str; 2] = ["in specfile ", "in test file "];

static FAILED: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^\s*not ok\b(?: [0-9]+)?(?: -)?\s*",
		r"(?P<name>.*?)(?:\s+#\s*(?P<directive>(?i:todo|skip)\b).*)?$",
	))
});
static RESULT: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\s*(?:not )?ok(?: [0-9]+|\s*$)|^\s*[0-9]+\.\.[0-9]+(?:\s|$)"));

pub(crate) enum TapResult<'run> {
	Fine,
	Placed(Known<'run>, Finding),
	Unplaced,
}

pub(crate) struct TapBlock<'run> {
	pub end: usize,
	pub result: TapResult<'run>,
}

impl<'run> TapBlock<'run> {
	pub(crate) fn read(page: &Page<'_>, resolver: &Resolver<'run>, start: usize) -> Option<Self> {
		let line = page.line(start);
		if !line.trim_start().starts_with(is_result_start) || !RESULT.fits(line) {
			return None;
		}
		let first = start.saturating_add(1);
		let limit = (line.trim_start().starts_with('n')
			|| page.line(first).trim() == DOCUMENT_START)
			.then(|| indent(line));
		let end = (first..page.len())
			.find(|position| !is_body(page.line(*position), limit))
			.unwrap_or_else(|| page.len());
		page.mark_all(start..end);
		let failed = FAILED
			.capture(line)
			.filter(|captures| group(captures, "directive").is_none());
		let result = failed.map_or(TapResult::Fine, |captures| {
			let body: Vec<&str> = (first..end)
				.map(|position| page.line(position).trim_start_matches(REMARK))
				.filter(|bare| !bare.is_empty() && !matches!(*bare, DOCUMENT_START | "..."))
				.collect();
			let name = without_failed_mark(group(&captures, "name").unwrap_or_default());
			failure(resolver, name, &body)
		});
		Some(Self { end, result })
	}
}

fn failure<'run>(resolver: &Resolver<'run>, name: &str, body: &[&str]) -> TapResult<'run> {
	let mut alone = None;
	let mut place = None;
	let test_file = body
		.iter()
		.rev()
		.find(|line| TEST_FILE_LIST.iter().any(|start| line.contains(start)));
	for line in test_file.into_iter().chain(body) {
		let found = hit_list(resolver, line);
		if let Some(hit) = placed(line, &found) {
			place = Some((hit.hit.known, hit.anchor.line, hit.anchor.column));
			break;
		}
		alone = alone.or_else(|| found.first().map(|hit| (hit.known, None, None)));
	}
	let message = if name.is_empty() { "not ok" } else { name };
	place
		.or(alone)
		.map_or(TapResult::Unplaced, |(known, line, column)| {
			TapResult::Placed(
				known,
				Finding {
					column,
					line,
					..Finding::error(message)
				}
				.detailed(body.join("\n")),
			)
		})
}

const fn is_result_start(first: char) -> bool {
	first.is_ascii_digit() || matches!(first, 'n' | 'o')
}

fn is_body(line: &str, limit: Option<usize>) -> bool {
	!RESULT.fits(line)
		&& (line.trim_start().starts_with('#') || limit.is_some_and(|known| indent(line) > known))
}
