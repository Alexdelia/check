use std::env::consts::ARCH;

use listener::{Machine, Rule};

use crate::call::Call;
use crate::change_call::CHANGE_LIST;
use crate::look_call::LOOK_LIST;
use crate::side_call::SIDE_LIST;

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
		call_list().find(|call| call.number(self) == Some(number))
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

	fn machine(self) -> Machine {
		Machine {
			architecture: self.code(),
			foreign_from: FOREIGN_FROM,
			rule_list: call_list()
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

pub(crate) fn call_list() -> impl Iterator<Item = &'static Call> {
	LOOK_LIST.iter().chain(&CHANGE_LIST).chain(&SIDE_LIST)
}

pub(crate) fn machine_list(architecture_list: &[Architecture]) -> Vec<Machine> {
	architecture_list
		.iter()
		.copied()
		.map(Architecture::machine)
		.collect()
}
