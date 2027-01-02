use std::path::Path;

use crate::attribute::{INPUT, UNSET, text_rule};
use crate::attribute_answer::AttributeQuestion;
use crate::{Git, GitError, Tree};

const ATTRIBUTE_LIST: [&str; 3] = ["crlf", "eol", "text"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Conversion {
	Always,
	Configured,
	Never,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EndingAttribute {
	pub conversion: Conversion,
	pub rule: Option<EndingRule>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndingRule {
	CarriageReturnNewline,
	Newline,
}

impl EndingAttribute {
	fn of(crlf: &[u8], ending: &[u8], given: &[u8]) -> Self {
		let text = text_rule(given, crlf);
		if text == Some(UNSET) {
			return Self {
				conversion: Conversion::Never,
				rule: None,
			};
		}
		let rule = match ending {
			b"crlf" => Some(EndingRule::CarriageReturnNewline),
			b"lf" => Some(EndingRule::Newline),
			_ if text == Some(INPUT) => Some(EndingRule::Newline),
			_ => None,
		};
		Self {
			conversion: if text.is_some() || rule.is_some() {
				Conversion::Always
			} else {
				Conversion::Configured
			},
			rule,
		}
	}
}

pub fn ending_attribute_list(
	git: &Git<'_>,
	tree: Option<&Tree>,
	path_list: &[&Path],
) -> Result<Vec<EndingAttribute>, GitError> {
	let answer_list = AttributeQuestion {
		attribute_list: &ATTRIBUTE_LIST,
		git,
		path_list,
		tree,
	}
	.answer()?;
	Ok(answer_list
		.iter()
		.map(|answer| match answer.as_slice() {
			[crlf, ending, text] => EndingAttribute::of(crlf, ending, text),
			_ => EndingAttribute::of(&[], &[], &[]),
		})
		.collect())
}
