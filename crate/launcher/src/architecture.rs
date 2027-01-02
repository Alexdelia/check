use std::env::consts::ARCH;

use listener::{Machine, Rule};

use crate::call::Call;
use crate::change_call::CHANGE_LIST;
use crate::look_call::LOOK_LIST;
use crate::mark_call::MARK_LIST;
use crate::side_call::SIDE_LIST;
use crate::signal_call::SIGNAL_LIST;

const FOREIGN_FROM: u32 = 0x4000_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Architecture {
	Aarch64,
	I386,
	X8664,
}

impl Architecture {
	#[must_use]
	pub fn call(self, number: u32) -> Option<&'static Call> {
		call_list(true).find(|call| call.number(self) == Some(number))
	}

	const fn code(self) -> u32 {
		match self {
			Self::Aarch64 => 0xc000_00b7,
			Self::I386 => 0x4000_0003,
			Self::X8664 => 0xc000_003e,
		}
	}

	#[must_use]
	pub fn here() -> &'static [Self] {
		Self::list(ARCH)
	}

	pub(crate) fn list(processor: &str) -> &'static [Self] {
		match processor {
			"aarch64" => &[Self::Aarch64],
			"x86_64" => &[Self::X8664, Self::I386],
			_ => &[],
		}
	}

	fn machine(self, is_marked: bool) -> Machine {
		Machine {
			architecture: self.code(),
			foreign_from: FOREIGN_FROM,
			rule_list: call_list(is_marked)
				.filter_map(|call| {
					call.number(self).map(|number| Rule {
						condition: call.deed().condition(),
						number,
					})
				})
				.collect(),
		}
	}

	#[must_use]
	pub fn of(code: u32) -> Option<Self> {
		[Self::Aarch64, Self::I386, Self::X8664]
			.into_iter()
			.find(|architecture| architecture.code() == code)
	}
}

pub(crate) fn call_list(is_marked: bool) -> impl Iterator<Item = &'static Call> {
	let mark_list: &[Call] = if is_marked { &MARK_LIST } else { &[] };
	LOOK_LIST
		.iter()
		.chain(&CHANGE_LIST)
		.chain(&SIDE_LIST)
		.chain(&SIGNAL_LIST)
		.chain(mark_list)
}

pub(crate) fn machine_list(architecture_list: &[Architecture], is_marked: bool) -> Vec<Machine> {
	architecture_list
		.iter()
		.copied()
		.map(|architecture| architecture.machine(is_marked))
		.collect()
}
