use crate::Severity;
use crate::guess::anchor::Anchor;
use crate::guess::file_search::Hit;
use crate::guess::line_message::{diagnostic, has_letter, is_telling, trimmed};
use crate::guess::page::Page;

const BRACKET_LIST: &[(char, char)] = &[('(', ')'), ('[', ']')];
const DETAIL_LIMIT: usize = 6;
const NOTE_START_LIST: &[&str] = &["note: ", "stack backtrace:"];
const PANIC_END: &str = " at";

#[derive(Clone, Debug, Default)]
pub(crate) struct PlaceText<'text> {
	pub code: Option<&'text str>,
	pub detail: Option<String>,
	pub message: String,
	pub severity: Option<Severity>,
}

impl<'text> PlaceText<'text> {
	pub(crate) fn detailed(self, line_list: &[&str]) -> Self {
		Self {
			detail: (!line_list.is_empty()).then(|| line_list.join("\n")),
			..self
		}
	}

	pub(crate) fn of(line: &'text str) -> Self {
		Self {
			message: trimmed(line).to_owned(),
			..Self::default()
		}
	}
}

pub(crate) fn place_message<'text>(
	page: &Page<'text>,
	position: usize,
	hit: Hit<'_>,
	anchor: Anchor,
) -> PlaceText<'text> {
	let line = page.mark(position);
	let before = line.get(..hit.start).unwrap_or_default();
	let after = line.get(anchor.end..).unwrap_or_default();
	if let Some(around) = around_bracket(before, after) {
		return PlaceText {
			message: around,
			..PlaceText::default()
		};
	}
	let (lead, rest) = (trimmed(before), trimmed(after));
	if let Some(told) = told_below(page, position, lead, after) {
		return told;
	}
	if is_telling(rest) {
		return PlaceText {
			severity: lead_severity(lead),
			..PlaceText::of(rest)
		};
	}
	if is_telling(lead) {
		return led(page, position, lead, after);
	}
	if let Some(above) = page.above(position) {
		return PlaceText {
			code: rule(rest),
			..PlaceText::of(page.mark(above))
		};
	}
	marked_below(page, position)
		.or_else(|| {
			let previous = page.previous_message(position)?;
			(!has_letter(rest) && !has_letter(lead)).then(|| PlaceText::of(page.mark(previous)))
		})
		.unwrap_or_else(|| PlaceText::of(if has_letter(rest) { rest } else { lead }))
}

pub(crate) fn lead_severity(lead: &str) -> Option<Severity> {
	let word = lead
		.split(|character: char| !character.is_ascii_alphabetic())
		.find(|word| !word.is_empty())?;
	Severity::from_long_word(word)
}

fn around_bracket(before: &str, after: &str) -> Option<String> {
	let (_, close) = BRACKET_LIST
		.iter()
		.find(|(open, _)| before.ends_with(*open))?;
	let (_, outside) = after.split_once(*close)?;
	let head = before.get(..before.len().checked_sub(1)?)?.trim();
	let whole = trimmed(&format!("{head} {tail}", tail = outside.trim())).to_owned();
	is_telling(&whole).then_some(whole)
}

fn led<'text>(
	page: &Page<'text>,
	position: usize,
	lead: &'text str,
	after: &'text str,
) -> PlaceText<'text> {
	let next = page.line(position.saturating_add(1)).trim();
	if after.trim() == ":" && has_letter(next) {
		let line_list: Vec<&str> = page
			.below(position)
			.take_while(|below| {
				!NOTE_START_LIST
					.iter()
					.any(|start| page.line(*below).starts_with(start))
			})
			.take(DETAIL_LIMIT.saturating_add(1))
			.map(|below| page.mark(below).trim())
			.collect();
		let head = lead.strip_suffix(PANIC_END).unwrap_or(lead);
		return PlaceText {
			message: format!("{head}: {next}"),
			..PlaceText::default()
		}
		.detailed(line_list.get(1..).unwrap_or_default());
	}
	PlaceText {
		code: rule(trimmed(after)),
		..PlaceText::of(lead)
	}
}

fn marked_below<'text>(page: &Page<'text>, position: usize) -> Option<PlaceText<'text>> {
	let marked: Vec<&str> = page
		.below(position)
		.filter(|below| page.line(*below).trim_start().starts_with('^'))
		.map(|below| trimmed(page.mark(below)))
		.filter(|below| has_letter(below))
		.collect();
	let (first, more) = marked.split_first()?;
	Some(PlaceText::of(first).detailed(more))
}

fn rule(text: &str) -> Option<&str> {
	let is_rule = text.contains(['_', '-'])
		&& text
			.chars()
			.all(|character| character.is_ascii_lowercase() || matches!(character, '_' | '-'));
	is_rule.then_some(text)
}

fn told_below<'text>(
	page: &Page<'text>,
	position: usize,
	lead: &str,
	after: &'text str,
) -> Option<PlaceText<'text>> {
	let below = page
		.deeper(position)
		.filter(|_| after.trim_end().ends_with(':'))?;
	let (next, rest) = (page.mark(below), trimmed(after));
	let told = PlaceText {
		severity: lead_severity(lead),
		..PlaceText::of(next)
	};
	Some(if !is_telling(rest) {
		told
	} else if diagnostic(&told.message).code.is_some() {
		told.detailed(&[rest])
	} else {
		PlaceText {
			message: format!("{rest}: {next}", next = trimmed(next)),
			..told
		}
	})
}
