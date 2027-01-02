use std::borrow::Cow;

use granit_parser::{ScalarStyle, Tag};

use crate::node::Node;

const MERGE_WORD: &str = "<<";
const WORD_TAG_LIST: [&str; 3] = ["bool", "int", "null"];

#[derive(Debug)]
pub(crate) struct Scalar<'text> {
	pub is_merge: bool,
	pub is_word: bool,
	pub node: Node,
	pub text: Cow<'text, str>,
}

impl<'text> Scalar<'text> {
	pub(crate) fn new(text: Cow<'text, str>, style: ScalarStyle, tag: Option<&Tag>) -> Self {
		let is_word = tag.map_or_else(
			|| style.is_plain(),
			|known| {
				known
					.core_suffix()
					.is_some_and(|name| WORD_TAG_LIST.contains(&name))
			},
		);
		Self {
			is_merge: is_word && text == MERGE_WORD,
			is_word,
			node: if is_word {
				word_node(&text)
			} else {
				Node::Text(text.clone().into_owned())
			},
			text,
		}
	}
}

fn number(text: &str) -> Option<i64> {
	text.parse()
		.ok()
		.filter(|found: &i64| found.to_string() == text)
}

fn word_node(text: &str) -> Node {
	match text {
		"" | "NULL" | "Null" | "null" | "~" => Node::Null,
		"FALSE" | "False" | "NO" | "No" | "OFF" | "Off" | "false" | "no" | "off" => {
			Node::Flag(false)
		}
		"ON" | "On" | "TRUE" | "True" | "YES" | "Yes" | "on" | "true" | "yes" => Node::Flag(true),
		_ => number(text).map_or_else(|| Node::Text(text.to_owned()), Node::Number),
	}
}
