use crate::guess::file_search::Hit;
use crate::guess::line_message::{diagnostic, has_letter, is_telling, trimmed};
use crate::guess::line_tone::{is_bad, is_chatter, is_command, is_progress};
use crate::guess::page::{Page, indent};
use crate::guess::place_message::lead_severity;
use crate::guess::resolver::Known;
use crate::{Finding, Severity};

const BRACKET_LIST: &[char] = &['(', ')', '[', ']'];
const DIFFERENCE: &str = "differs";
const DIFFERENCE_START_LIST: &[&str] = &["--- ", "+++ "];
const QUOTE_LIST: &[char] = &['"', '\'', '`'];
const SETTING_WORD_LIST: &[&str] = &["config", "configfile", "configuration", "settings"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Weight {
	Bad,
	Plain,
	Progress,
}

#[derive(Clone, Debug)]
pub(crate) struct Mention<'run> {
	pub is_alone: bool,
	pub is_difference: bool,
	pub known: Known<'run>,
	pub message: String,
	pub severity: Option<Severity>,
	pub weight: Weight,
}

impl Mention<'_> {
	pub(crate) fn finding(&self) -> Finding {
		let told = diagnostic(&self.message);
		Finding {
			code: told.code.map(ToOwned::to_owned),
			severity: told.severity.or(self.severity).unwrap_or_default(),
			..Finding::error(if is_severity(told.message) {
				""
			} else {
				told.message
			})
		}
	}
}

pub(crate) fn mention<'run>(
	page: &Page<'_>,
	position: usize,
	hit_list: &[Hit<'run>],
) -> Option<Mention<'run>> {
	let line = page.line(position);
	let hit = hit_list.first()?;
	let (before, after) = (line.get(..hit.start)?, line.get(hit.end..)?);
	let (lead, rest) = (trimmed(before), trimmed(after));
	let is_alone = ![lead, rest]
		.iter()
		.any(|text| text.contains(char::is_alphanumeric));
	if is_setting(lead) || !(is_alone || hit.is_path_like()) {
		return None;
	}
	let is_difference = DIFFERENCE_START_LIST
		.iter()
		.any(|start| line.starts_with(start));
	let is_quoted = before.ends_with(QUOTE_LIST) && after.starts_with(QUOTE_LIST);
	let message = if is_chatter(line) {
		trimmed(line).to_owned()
	} else if is_difference {
		DIFFERENCE.to_owned()
	} else if is_alone {
		sentence_around(page, position)
	} else if hit_list.len() > 1 || (is_quoted && has_letter(lead) && has_letter(rest)) {
		trimmed(line).to_owned()
	} else {
		better_side(rest, lead).to_owned()
	};
	let (start, end) = if is_alone {
		(message.as_str(), "")
	} else {
		(before, after)
	};
	let weight = if is_command(line) || is_progress(start, end) {
		Weight::Progress
	} else if [lead, rest, message.as_str()].into_iter().any(is_bad) {
		Weight::Bad
	} else {
		Weight::Plain
	};
	Some(Mention {
		is_alone,
		is_difference,
		known: hit.known,
		message,
		severity: lead_severity(lead),
		weight,
	})
}

fn better_side<'text>(rest: &'text str, lead: &'text str) -> &'text str {
	[rest, lead]
		.into_iter()
		.find(|text| is_telling(text))
		.or_else(|| [rest, lead].into_iter().find(|text| has_letter(text)))
		.unwrap_or(rest)
}

fn is_setting(lead: &str) -> bool {
	lead.rsplit(|character: char| !character.is_alphanumeric())
		.find(|word| !word.is_empty())
		.is_some_and(|word| SETTING_WORD_LIST.contains(&word.to_ascii_lowercase().as_str()))
}

fn is_severity(message: &str) -> bool {
	Severity::from_long_word(message.trim_matches(BRACKET_LIST)).is_some()
}

fn sentence_around(page: &Page<'_>, position: usize) -> String {
	let line = page.line(position);
	if let Some(before) = position
		.checked_sub(1)
		.filter(|_| !line.trim_end().ends_with(':'))
	{
		let next = position.saturating_add(1);
		let (start, end) = (page.line(before).trim(), page.line(next).trim());
		let is_sentence = has_letter(start)
			&& !page.is_read(before)
			&& indent(page.line(before)) <= indent(line)
			&& end.starts_with(char::is_lowercase)
			&& end.contains(' ');
		if is_sentence {
			page.mark_all(before..next.saturating_add(1));
			return format!("{start} {end}");
		}
	}
	page.above(position)
		.or_else(|| page.heading(position))
		.map_or_else(String::new, |above| trimmed(page.line(above)).to_owned())
}
