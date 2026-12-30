use crate::ShellPlace;
use crate::shell_place::named_position;

const BAR: char = '|';
const ERROR_KEYWORD: &str = "error:";
const FIRST_LINE_COUNT: usize = 5;
const LAST_LINE_COUNT: usize = 7;

pub(crate) fn detail_list(trace: &str, is_message: impl Fn(&str) -> bool) -> Vec<String> {
	let line_list: Vec<&str> = trace
		.lines()
		.skip_while(|line| !error_message(line).is_some_and(&is_message))
		.skip(1)
		.take_while(|line| error_message(line).is_none())
		.filter(|line| {
			!line.trim().is_empty() && named_position(line).is_none() && !is_source(line)
		})
		.collect();
	shortened(&aligned(&line_list))
}

pub(crate) fn error_message(line: &str) -> Option<&str> {
	line.trim_start()
		.strip_prefix(ERROR_KEYWORD)
		.map(|message| message.trim().trim_end_matches('.'))
}

pub(crate) fn excerpt(trace: &str, place: &ShellPlace) -> Vec<String> {
	let is_named = |line: &str| {
		named_position(line).is_some_and(|(source, line_number, column)| {
			line_number == place.line
				&& column == place.column
				&& source.ends_with(&*place.path.to_string_lossy())
		})
	};
	let line_list: Vec<&str> = trace.lines().collect();
	let start = line_list
		.iter()
		.rposition(|line| is_named(line))
		.map_or(line_list.len(), |position| position.saturating_add(1));
	line_list
		.into_iter()
		.skip(start)
		.take_while(|line| is_source(line))
		.map(str::to_owned)
		.collect()
}

fn aligned(line_list: &[&str]) -> Vec<String> {
	let margin = line_list
		.iter()
		.map(|line| line.len().saturating_sub(line.trim_start().len()))
		.min()
		.unwrap_or_default();
	line_list
		.iter()
		.map(|line| line.get(margin..).unwrap_or(line).trim_end().to_owned())
		.collect()
}

fn is_source(line: &str) -> bool {
	line.trim_start()
		.trim_start_matches(|letter: char| letter.is_ascii_digit())
		.starts_with(BAR)
}

fn shortened(line_list: &[String]) -> Vec<String> {
	let left_out = line_list
		.len()
		.saturating_sub(FIRST_LINE_COUNT.saturating_add(LAST_LINE_COUNT));
	if left_out <= 1 {
		return line_list.to_vec();
	}
	let last = FIRST_LINE_COUNT.saturating_add(left_out);
	line_list
		.iter()
		.take(FIRST_LINE_COUNT)
		.cloned()
		.chain([format!(".. {left_out} more lines")])
		.chain(line_list.iter().skip(last).cloned())
		.collect()
}
