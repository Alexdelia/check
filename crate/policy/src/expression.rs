use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use regex::bytes::{Regex, RegexBuilder};

use crate::byte_search::byte_position;

static COMPILED_MAP: LazyLock<RwLock<HashMap<String, Compiled>>> = LazyLock::new(RwLock::default);

type Compiled = Arc<Result<Expression, String>>;

pub(crate) struct Expression {
	line: Regex,
	whole: Option<Regex>,
}

impl Expression {
	pub(crate) fn may_match_a_line_of(&self, content: &[u8]) -> bool {
		byte_position(content, b'\r').is_some()
			|| self
				.whole
				.as_ref()
				.is_none_or(|whole| whole.is_match(content))
	}

	fn new(pattern: &str) -> Result<Self, regex::Error> {
		Ok(Self {
			line: Regex::new(pattern)?,
			whole: whole_content_regex(pattern),
		})
	}

	pub(crate) const fn on_line(&self) -> &Regex {
		&self.line
	}
}

pub(crate) fn compiled(pattern: &str) -> Compiled {
	let known = COMPILED_MAP
		.read()
		.unwrap_or_else(PoisonError::into_inner)
		.get(pattern)
		.cloned();
	known.unwrap_or_else(|| {
		let fresh = Arc::new(Expression::new(pattern).map_err(|error| reason(&error)));
		Arc::clone(
			COMPILED_MAP
				.write()
				.unwrap_or_else(PoisonError::into_inner)
				.entry(pattern.to_owned())
				.or_insert(fresh),
		)
	})
}

#[must_use]
pub fn pattern_error(pattern: &str) -> Option<String> {
	compiled(pattern).as_ref().as_ref().err().cloned()
}

fn reason(error: &regex::Error) -> String {
	let text = error.to_string();
	let last = text.lines().last().unwrap_or_default().trim();
	let reason = last.strip_prefix("error: ").unwrap_or(last);
	format!("invalid regex: {reason}")
}

fn whole_content_regex(pattern: &str) -> Option<Regex> {
	let anchors_text = pattern.contains(r"\A") || pattern.contains(r"\z");
	let may_disable_flag = pattern.contains("(?") && pattern.contains('-');
	if anchors_text || may_disable_flag {
		return None;
	}
	RegexBuilder::new(pattern).multi_line(true).build().ok()
}
