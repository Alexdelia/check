use std::sync::LazyLock;

use crate::guess::block::{Block, Frame};
use crate::guess::page::{Page, indent};
use crate::guess::resolver::Resolver;
use crate::guess::trace_group::frame;
use crate::matcher::{Matcher, group};

const ERROR_START: &str = "E  ";
const REPEATED_LIST: &[&str] = &["Failing tests:", "failures:"];
const GROUP_END: &str = "::endgroup::";

static DART_FAILURE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"^(?:[0-9:]+ \+[0-9]+[^:]*: |::group::\W*)",
		r"(?:\S+\.dart: )?(?P<name>.+) (?:\[E\]|\(failed\))$",
	))
});
static DART_FRAME: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^\s*(?:(?:dart|package):\S+|\S+\.dart)(?: [0-9]+:[0-9]+)?\s{2,}\S")
});
static PYTEST_FRAME: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\S.*:[0-9]+: ?(?:in \S+|[\w.]*)$"));
static PYTEST_TITLE: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^_{3,} (?P<name>\S.*?) _{3,}$"));
static SECTION: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^(?:={3,} (?P<name>\S.*?) ={3,}|_{3,} \S.* _{3,})$"));

pub(crate) fn dart_failure<'run, 'text>(
	page: &Page<'text>,
	resolver: &Resolver<'run>,
	start: usize,
) -> Option<Block<'run, 'text>> {
	let title = page.line(start);
	if !title.ends_with([']', ')']) {
		return None;
	}
	let captures = DART_FAILURE.capture(title)?;
	let name = group(&captures, "name")?;
	let is_grouped = title.starts_with("::");
	let mut end = start.saturating_add(1);
	while end < page.len() && is_in_dart_failure(page.line(end), is_grouped) {
		end = end.saturating_add(1);
	}
	let (trace_list, text_list): (Vec<&str>, Vec<&str>) = (start.saturating_add(1)..end)
		.map(|position| page.line(position))
		.filter(|line| !line.trim().is_empty())
		.partition(|line| DART_FRAME.fits(line));
	let frame_list: Vec<Frame<'run>> = trace_list
		.into_iter()
		.filter_map(|line| frame(resolver, line))
		.collect();
	let told_list: Vec<&str> = text_list.into_iter().map(str::trim).collect();
	let (message, more) = told_list.split_first()?;
	if frame_list.is_empty() {
		return None;
	}
	page.mark_all(start..end);
	let detail_list: Vec<&str> = more.iter().copied().chain([name]).collect();
	Some(Block::told(end, &frame_list, message, &detail_list))
}

pub(crate) fn pytest_failure<'run, 'text>(
	page: &Page<'text>,
	resolver: &Resolver<'run>,
	start: usize,
) -> Option<Block<'run, 'text>> {
	let title = page.line(start);
	if !title.starts_with('_') {
		return None;
	}
	let captures = PYTEST_TITLE.capture(title)?;
	let name = group(&captures, "name")?;
	let first = start.saturating_add(1);
	let end = section_end(page, first);
	let mut frame_list: Vec<Frame<'run>> = Vec::new();
	let mut error_list: Vec<&str> = Vec::new();
	let mut last = "";
	for line in (first..end).map(|position| page.line(position)) {
		if let Some(error) = line.strip_prefix(ERROR_START) {
			error_list.push(error.trim());
		} else {
			let found = PYTEST_FRAME
				.fits(line)
				.then(|| frame(resolver, line))
				.flatten();
			if let Some(known) = found {
				last = line.rsplit(": ").next().unwrap_or_default();
				frame_list.push(known);
			}
		}
	}
	if frame_list.is_empty() {
		return None;
	}
	page.mark_all(start..end);
	frame_list.reverse();
	let (message, more) = error_list
		.split_first()
		.map_or((last, &[][..]), |(message, more)| (*message, more));
	let detail_list: Vec<&str> = more.iter().copied().chain([name]).collect();
	Some(Block::told(end, &frame_list, message, &detail_list))
}

pub(crate) fn repeated_end(page: &Page<'_>, start: usize) -> Option<usize> {
	let line = page.line(start);
	let first = start.saturating_add(1);
	let is_pytest = line.starts_with('=') && line.contains(" short test summary info ");
	if is_pytest {
		let end = section_end(page, first);
		let is_repeated = |position: &usize| {
			let text = page.line(*position);
			text.starts_with("FAILED ") || text.starts_with("ERROR ")
		};
		for position in (first..end).filter(is_repeated) {
			let _: &str = page.mark(position);
		}
		return Some(first);
	}
	REPEATED_LIST.contains(&line).then(|| {
		let end = page.below(start).last().unwrap_or(start).saturating_add(1);
		page.mark_all(start..end);
		end
	})
}

fn is_in_dart_failure(line: &str, is_grouped: bool) -> bool {
	if is_grouped {
		line != GROUP_END
	} else {
		line.trim().is_empty() || indent(line) > 0
	}
}

fn section_end(page: &Page<'_>, first: usize) -> usize {
	(first..page.len())
		.find(|position| SECTION.fits(page.line(*position)))
		.unwrap_or_else(|| page.len())
}
