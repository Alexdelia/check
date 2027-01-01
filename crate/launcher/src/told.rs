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
			[limit, rest @ ..] => Order::read(word_list).map_or_else(
				|| Self {
					file_limit: Some(limit),
					order: Order::read(rest),
				},
				|order| Self {
					file_limit: None,
					order: Some(order),
				},
			),
			[] => Self::default(),
		}
	}
}
