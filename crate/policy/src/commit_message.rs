use crate::expression::compiled;
use crate::locator::{Location, column_after};
use crate::message_form::MessageForm;
use crate::policy::CommitMessage;
use crate::violation::Violation;

const WRITTEN_BY_GIT_LIST: [&[u8]; 14] = [
	b"Merge branch '",
	b"Merge branches '",
	b"Merge commit '",
	b"Merge commits '",
	b"Merge pull request #",
	b"Merge remote-tracking branch '",
	b"Merge remote-tracking branches '",
	b"Merge tag '",
	b"Merge tags '",
	b"Reapply \"",
	b"Revert \"",
	b"amend! ",
	b"fixup! ",
	b"squash! ",
];

struct Row<'content> {
	number: u32,
	text: &'content [u8],
}

pub(crate) fn judge(content: &[u8], rule: &CommitMessage, form: &MessageForm) -> Vec<Violation> {
	let mut row_list = form.kept_list(content).map(|line| Row {
		number: line.number,
		text: line.body,
	});
	let Some(subject) = row_list.next() else {
		return vec![Violation::on_line(1, "empty commit message")];
	};
	if subject.text.is_empty() {
		return vec![Violation::on_line(
			subject.number,
			"the first line is empty",
		)];
	}
	if WRITTEN_BY_GIT_LIST
		.iter()
		.any(|prefix| subject.text.starts_with(prefix))
	{
		return Vec::new();
	}
	let mut violation_list = subject_violation_list(&subject, rule);
	violation_list.extend(body_violation(row_list, rule.body));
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
	let convention = rule
		.convention
		.as_ref()
		.and_then(|convention| convention.fault(&String::from_utf8_lossy(subject.text)))
		.map(|fault| Violation::on_line(subject.number, fault));
	let mismatch = rule
		.pattern
		.as_deref()
		.and_then(|pattern| mismatch(subject, pattern));
	[too_long, not_ascii, convention, mismatch]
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
	allows_body: bool,
) -> Option<Violation> {
	let second = row_list.next()?;
	if !second.text.is_empty() {
		return Some(Violation::on_line(
			second.number,
			"no empty line below the first line",
		));
	}
	if allows_body {
		return None;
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
