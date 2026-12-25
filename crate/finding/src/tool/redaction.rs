use std::collections::BTreeSet;
use std::ops::Bound;
use std::sync::LazyLock;

use crate::matcher::{Matcher, group};

const REDACTED: &str = "REDACTED";
const SECRET_LINE_MINIMUM: usize = 8;

static PUBLIC_FIELD: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new("^(?:Author|Commit|Date|Email|Entropy|File|Fingerprint|Line|Link|RuleID|Tags):")
});
static SECRET_FIELD: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new("^(?P<name>Finding|Match|Secret):"));
static SECRET_KEY: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r#"(?s)"(?P<name>Line|Match|Message|Secret)"\s*:\s*"(?:[^"\\]|\\.)*(?:"|\\?$)"#)
});

#[derive(Default)]
pub(crate) struct Redaction {
	secret_set: BTreeSet<String>,
}

impl Redaction {
	pub(crate) fn add(&mut self, secret: &str) {
		let line_list = secret
			.lines()
			.map(str::trim)
			.filter(|line| line.len() >= SECRET_LINE_MINIMUM);
		self.secret_set.extend(
			line_list
				.chain([secret])
				.filter(|part| !part.is_empty() && *part != REDACTED)
				.map(ToOwned::to_owned),
		);
	}

	pub(crate) fn apply(&self, text: &str) -> String {
		let known = self.without_secret(text);
		without_secret_field(&SECRET_KEY.replace(&known, r#""$name":"REDACTED""#))
	}

	fn longest_at_start(&self, text: &str) -> Option<&str> {
		let mut start = text;
		loop {
			let secret = self
				.secret_set
				.range::<str, _>((Bound::Unbounded, Bound::Included(start)))
				.next_back()?;
			if start.starts_with(secret.as_str()) {
				return Some(secret);
			}
			start = common_start(start, secret);
		}
	}

	fn without_secret(&self, text: &str) -> String {
		if self.secret_set.is_empty() {
			return text.to_owned();
		}
		let mut clean = String::with_capacity(text.len());
		let mut hidden_end = 0;
		for (offset, character) in text.char_indices() {
			let rest = text.get(offset..).unwrap_or_default();
			if let Some(secret) = self.longest_at_start(rest) {
				if offset >= hidden_end {
					clean.push_str(REDACTED);
				}
				hidden_end = hidden_end.max(offset.saturating_add(secret.len()));
			}
			if offset >= hidden_end {
				clean.push(character);
			}
		}
		clean
	}
}

pub(crate) fn is_field(line: &str) -> bool {
	PUBLIC_FIELD.capture(line).is_some() || SECRET_FIELD.capture(line).is_some()
}

fn common_start<'text>(text: &'text str, other: &str) -> &'text str {
	let length = text
		.chars()
		.zip(other.chars())
		.take_while(|(left, right)| left == right)
		.map(|(character, _)| character.len_utf8())
		.sum();
	text.get(..length).unwrap_or_default()
}

fn without_secret_field(text: &str) -> String {
	let mut line_list = Vec::new();
	let mut is_secret = false;
	for line in text.lines() {
		if let Some(captures) = SECRET_FIELD.capture(line) {
			is_secret = true;
			let name = group(&captures, "name").unwrap_or_default();
			line_list.push(format!("{name}: {REDACTED}"));
		} else {
			is_secret &= PUBLIC_FIELD.capture(line).is_none();
			if !is_secret {
				line_list.push(line.to_owned());
			}
		}
	}
	line_list.join("\n")
}
