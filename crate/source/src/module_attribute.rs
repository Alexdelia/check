use crate::argument::is_opening;
use crate::token::Token;
use crate::token_group::{closes_group, part_list};

const CONDITIONAL: &str = "cfg_attr";
const DEEPEST_CONDITION: usize = 16;
const OLD_SKIP: &str = "rustfmt_skip";
const PATH: &str = "path";
const SKIP: &str = "skip";
const TOOL: &str = "rustfmt";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct PathAttribute {
	pub conditional_path_list: Vec<String>,
	pub is_skipped: bool,
	pub path: Option<String>,
}

impl PathAttribute {
	pub(crate) fn add(&mut self, attribute: &[Token]) {
		self.is_skipped |= is_skip(attribute);
		match attribute {
			[name, equal, value] if name.is_word(PATH) && equal.is_sign('=') => {
				if self.path.is_none() {
					self.path = value.literal().map(str::to_owned);
				}
			}
			_ => self
				.conditional_path_list
				.extend(nested_path_list(attribute).map(str::to_owned)),
		}
	}
}

fn is_skip(attribute: &[Token]) -> bool {
	let mut rest = attribute;
	for _ in 0..DEEPEST_CONDITION {
		rest = match rest {
			[only] => return only.is_word(OLD_SKIP),
			[tool, first, second, name] => {
				return tool.is_word(TOOL)
					&& first.is_sign(':')
					&& second.is_sign(':')
					&& name.is_word(SKIP);
			}
			[name, opening, inside @ .., _] if name.is_word(CONDITIONAL) && is_opening(opening) => {
				let &[_, given] = part_list(inside).as_slice() else {
					return false;
				};
				given
			}
			_ => return false,
		};
	}
	false
}

fn nested_path_list(attribute: &[Token]) -> impl Iterator<Item = &str> {
	attribute.windows(5).filter_map(|window| match window {
		[before, name, equal, value, after]
			if (is_opening(before) || before.is_sign(','))
				&& name.is_word(PATH)
				&& equal.is_sign('=')
				&& (closes_group(after) || after.is_sign(',')) =>
		{
			value.literal()
		}
		_ => None,
	})
}
