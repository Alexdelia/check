use std::iter;

use libc::{SECCOMP_RET_ALLOW, SECCOMP_RET_USER_NOTIF, sock_filter};

const ALLOW: sock_filter = step(RETURN, SECCOMP_RET_ALLOW);
const ARCHITECTURE: u32 = 4;
const FEW: usize = 3;
const FIRST_ARGUMENT: usize = 16;
const IF_ANY_BIT: u16 = 0x45;
const IF_EQUAL: u16 = 0x15;
const IF_FROM: u16 = 0x35;
const JUMP: u16 = 0x05;
const LOAD: u16 = 0x20;
pub const MARK: u32 = 0x6368_6563;
const NOTIFY: sock_filter = step(RETURN, SECCOMP_RET_USER_NOTIF);
const NUMBER: u32 = 0;
const RETURN: u16 = 0x06;
const WORD: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Condition {
	Always,
	Unless {
		argument: usize,
		value: u32,
	},
	UnlessNull {
		argument: usize,
	},
	When {
		argument: usize,
		value: u32,
	},
	WhenAnyBit {
		argument: usize,
		unless: u32,
		wanted: u32,
	},
	WhenEither {
		argument: usize,
		value_list: [u32; 2],
	},
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Machine {
	pub architecture: u32,
	pub foreign_from: u32,
	pub rule_list: Vec<Rule>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rule {
	pub condition: Condition,
	pub number: u32,
}

impl Machine {
	fn code(&self) -> Vec<sock_filter> {
		let mut rule_list = self.rule_list.clone();
		rule_list.sort_unstable_by_key(|rule| rule.number);
		let inside: Vec<sock_filter> = iter::once(step(LOAD, NUMBER))
			.chain([jump(IF_FROM, self.foreign_from, 0, 1), NOTIFY])
			.chain(search(&rule_list))
			.collect();
		let length = u32::try_from(inside.len()).unwrap_or(u32::MAX);
		iter::once(jump(IF_EQUAL, self.architecture, 1, 0))
			.chain([step(JUMP, length)])
			.chain(inside)
			.collect()
	}
}

impl Rule {
	fn code(self) -> Vec<sock_filter> {
		let test = self.condition.code();
		let length = u8::try_from(test.len()).unwrap_or(u8::MAX);
		iter::once(jump(IF_EQUAL, self.number, 0, length))
			.chain(test)
			.collect()
	}
}

impl Condition {
	fn code(self) -> Vec<sock_filter> {
		match self {
			Self::Always => vec![NOTIFY],
			Self::Unless { argument, value } => vec![
				step(LOAD, low_word(argument)),
				jump(IF_EQUAL, value, 1, 0),
				NOTIFY,
				ALLOW,
			],
			Self::UnlessNull { argument } => vec![
				step(LOAD, low_word(argument)),
				jump(IF_EQUAL, 0, 0, 2),
				step(LOAD, low_word(argument).saturating_add(WORD)),
				jump(IF_EQUAL, 0, 1, 0),
				NOTIFY,
				ALLOW,
			],
			Self::When { argument, value } => vec![
				step(LOAD, low_word(argument)),
				jump(IF_EQUAL, value, 0, 1),
				NOTIFY,
				ALLOW,
			],
			Self::WhenAnyBit {
				argument,
				unless,
				wanted,
			} => vec![
				step(LOAD, low_word(argument)),
				jump(IF_ANY_BIT, unless, 2, 0),
				jump(IF_ANY_BIT, wanted, 0, 1),
				NOTIFY,
				ALLOW,
			],
			Self::WhenEither {
				argument,
				value_list: [first, second],
			} => vec![
				step(LOAD, low_word(argument)),
				jump(IF_EQUAL, first, 1, 0),
				jump(IF_EQUAL, second, 0, 1),
				NOTIFY,
				ALLOW,
			],
		}
	}
}

pub(crate) fn code(machine_list: &[Machine]) -> Vec<sock_filter> {
	iter::once(jump(IF_EQUAL, MARK, 0, 0))
		.chain([step(LOAD, ARCHITECTURE)])
		.chain(machine_list.iter().flat_map(Machine::code))
		.chain([NOTIFY])
		.collect()
}

const fn jump(test: u16, value: u32, when_true: u8, when_false: u8) -> sock_filter {
	sock_filter {
		code: test,
		jf: when_false,
		jt: when_true,
		k: value,
	}
}

fn low_word(argument: usize) -> u32 {
	let offset = argument
		.saturating_mul(size_of::<u64>())
		.saturating_add(FIRST_ARGUMENT);
	u32::try_from(offset).unwrap_or(u32::MAX)
}

fn search(rule_list: &[Rule]) -> Vec<sock_filter> {
	let (low_list, high_list) = rule_list
		.split_at_checked(rule_list.len().div_euclid(2))
		.unwrap_or_default();
	match high_list.first() {
		Some(middle) if rule_list.len() > FEW => {
			let low_code = search(low_list);
			let length = u32::try_from(low_code.len()).unwrap_or(u32::MAX);
			[jump(IF_FROM, middle.number, 0, 1), step(JUMP, length)]
				.into_iter()
				.chain(low_code)
				.chain(search(high_list))
				.collect()
		}
		_ => rule_list
			.iter()
			.flat_map(|rule| rule.code())
			.chain([ALLOW])
			.collect(),
	}
}

const fn step(code: u16, value: u32) -> sock_filter {
	jump(code, value, 0, 0)
}
