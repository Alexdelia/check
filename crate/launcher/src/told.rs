use std::ffi::{OsStr, OsString};

use crate::order::Order;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Told<'word> {
	pub file_limit: Option<&'word OsStr>,
	pub order: Option<Order<'word>>,
}

impl<'word> Told<'word> {
	pub(crate) fn read(word_list: &'word [OsString]) -> Self {
		match word_list {
			[limit] => Self {
				file_limit: Some(limit),
				order: None,
			},
			[limit, rest @ ..] if rest.len() == Order::LENGTH => Self {
				file_limit: Some(limit),
				order: Order::read(rest),
			},
			_ => Self {
				file_limit: None,
				order: Order::read(word_list),
			},
		}
	}
}
