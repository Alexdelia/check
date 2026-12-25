use crate::expression::compiled;
use crate::line::line_list;
use crate::locator::{Location, column_after};
use crate::policy::CommitMessage;
use crate::violation::Violation;

const ACCEPTED_PREFIX_LIST: [&[u8]; 5] =
	[b"Merge ", b"Revert \"", b"fixup! ", b"squash! ", b"amend! "];
const SCISSORS: &[u8] = b"# ------------------------ >8 ------------------------";

struct Row<'content> {
	number: u32,
	text: &'content [u8],
}

pub(crate) fn judge(content: &[u8], rule: &CommitMessage) -> Vec<Violation> {
	let mut row_list = line_list(content)
		.take_while(|line| line.body != SCISSORS)
		.filter(|line| !line.body.starts_with(b"#"))
		.map(|line| Row {
			number: line.number,
			text: line.body.trim_ascii_end(),
		})
		.skip_while(|row| row.text.is_empty());
	let Some(subject) = row_list.next() else {
		return vec![Violation::on_line(1, "empty commit message")];
	};
	if ACCEPTED_PREFIX_LIST
		.iter()
		.any(|prefix| subject.text.starts_with(prefix))
	{
		return Vec::new();
	}
	let mut violation_list = subject_violation_list(&subject, rule);
	if !rule.body {
		violation_list.extend(body_violation(row_list));
	}
	violation_list
}

fn subject_violation_list(subject: &Row<'_>, rule: &CommitMessage) -> Vec<Violation> {
	let length = String::from_utf8_lossy(subject.text).chars().count();
	let limit = rule.limit;
	let too_long = (length > limit).then(|| {
		Violation::on_line(
			subject.number,
			format!("subject of {length} characters, limit {limit}"),
		)
	});
	let not_ascii = rule.ascii.then(|| non_ascii(subject)).flatten();
	let mismatch = rule
		.pattern
		.as_deref()
		.and_then(|pattern| mismatch(subject, pattern));
	[too_long, not_ascii, mismatch]
		.into_iter()
		.flatten()
		.collect()
}

fn non_ascii(subject: &Row<'_>) -> Option<Violation> {
	let offset = subject.text.iter().position(|byte| !byte.is_ascii())?;
	let (before, rest) = subject.text.split_at_checked(offset)?;
	let location = Location {
		column: column_after(before),
		line: subject.number,
	};
	let chunk = rest.utf8_chunks().next()?;
	let refused = chunk.valid().chars().next().map_or_else(
		|| {
			let byte = chunk.invalid().first().copied().unwrap_or_default();
			format!("invalid UTF-8 byte 0x{byte:02X}")
		},
		|character| {
			let code = u32::from(character);
			format!("non-ASCII character U+{code:04X}")
		},
	);
	Some(Violation::at(location, format!("{refused} in subject")))
}

fn mismatch(subject: &Row<'_>, pattern: &str) -> Option<Violation> {
	let message = match compiled(pattern).as_ref().as_ref() {
		Ok(expression) if expression.on_line().is_match(subject.text) => return None,
		Ok(_) => format!("subject does not match `{pattern}`"),
		Err(reason) => reason.clone(),
	};
	Some(Violation::on_line(subject.number, message))
}

fn body_violation<'content>(
	mut row_list: impl Iterator<Item = Row<'content>>,
) -> Option<Violation> {
	let second = row_list.next()?;
	if !second.text.is_empty() {
		return Some(Violation::on_line(second.number, "text after the subject"));
	}
	let mut in_trailer = false;
	row_list
		.find(|row| {
			in_trailer = !row.text.is_empty()
				&& (is_trailer(row.text)
					|| (in_trailer && row.text.first().is_some_and(u8::is_ascii_whitespace)));
			!row.text.is_empty() && !in_trailer
		})
		.map(|row| {
			Violation::on_line(
				row.number,
				"commit body, keep only the subject and trailers",
			)
		})
}

fn is_trailer(text: &[u8]) -> bool {
	let token_len = text
		.iter()
		.take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'-')
		.count();
	let after = text.get(token_len..).unwrap_or_default();
	token_len > 0 && after.starts_with(b": ")
}
