use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use finding::Finding;

use crate::CoverageReport;
use crate::coverage_export::Position;
use crate::coverage_gap::Gap;
use crate::failure_finding::ProjectFolder;

const FUNCTION_KEYWORD: &str = "fn ";

pub(crate) fn gap_finding_list(
	report: &CoverageReport,
	gap_list: &[Gap],
	folder: ProjectFolder<'_>,
) -> Vec<Finding> {
	let mut source_map: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
	let mut finding_list = Vec::new();
	for gap in gap_list {
		let source = source_map
			.entry(gap.path.clone())
			.or_insert_with(|| source_line_list(&folder.workspace.join(&gap.path)));
		if is_wanted(report, gap, source) {
			let path = folder.inside(&gap.path).unwrap_or_else(|| {
				gap.path
					.strip_prefix(folder.root)
					.unwrap_or(&gap.path)
					.to_path_buf()
			});
			finding_list.push(
				Finding::error(message(gap, source))
					.at(path)
					.line(gap.start.line())
					.column(gap.start.column()),
			);
		}
	}
	finding_list
}

fn function_name(source: &[String], start: Position) -> Option<&str> {
	let line = source_line(source, start.line())?;
	let from = line
		.char_indices()
		.nth(usize::try_from(start.column().saturating_sub(1)).ok()?)?
		.0;
	let name = line
		.get(from..)?
		.split_once(FUNCTION_KEYWORD)?
		.1
		.split(|character: char| !(character.is_alphanumeric() || character == '_'))
		.next()?;
	(!name.is_empty()).then_some(name)
}

fn is_wanted(report: &CoverageReport, gap: &Gap, source: &[String]) -> bool {
	!report.region.meets(report.floor.region)
		|| (!report.line.meets(report.floor.line) && misses_line(gap, source))
		|| (!report.function.meets(report.floor.function) && gap.is_whole_function)
}

fn message(gap: &Gap, source: &[String]) -> String {
	let reason = if gap.is_shared {
		"not covered by any one instantiation"
	} else {
		"not covered"
	};
	let function =
		function_name(source, gap.function).map_or_else(String::new, |name| format!("`{name}` "));
	if gap.end.line() > gap.start.line() {
		format!(
			"{reason}: {function}lines {start}-{end}",
			end = gap.end.line(),
			start = gap.start.line()
		)
	} else {
		format!("{reason}: {function}line {line}", line = gap.start.line())
	}
}

fn misses_line(gap: &Gap, source: &[String]) -> bool {
	gap.end.line() > gap.start.line()
		|| source_line(source, gap.start.line()).is_none_or(|line| {
			line.chars()
				.take(usize::try_from(gap.start.column().saturating_sub(1)).unwrap_or(usize::MAX))
				.all(char::is_whitespace)
		})
}

fn source_line(source: &[String], number: u32) -> Option<&str> {
	source
		.get(usize::try_from(number.checked_sub(1)?).ok()?)
		.map(String::as_str)
}

fn source_line_list(path: &Path) -> Vec<String> {
	fs::read(path).map_or_else(
		|_| Vec::new(),
		|content| {
			String::from_utf8_lossy(&content)
				.lines()
				.map(str::to_owned)
				.collect()
		},
	)
}
