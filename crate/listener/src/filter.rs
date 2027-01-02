use std::iter;

use libc::{SECCOMP_RET_ALLOW, SECCOMP_RET_USER_NOTIF, sock_filter};

const ALLOW: sock_filter = step(RETURN, SECCOMP_RET_ALLOW);
const ARCHITECTURE: u32 = 4;
const FEW: usize = 3;
const FIRST_ARGUMENT: usize = 16;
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
	To {
		address: usize,
		argument: usize,
		value_list: &'static [u32],
	},
	Unless {
		argument: usize,
		value: u32,
	},
	UnlessNull {
		argument: usize,
	},
	UnlessOneOf {
		argument: usize,
		value_list: &'static [u32],
	},
	WhenOneOf {
		argument: usize,
		value_list: &'static [u32],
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
			Self::To {
				address,
				argument,
				value_list,
			} => null_test(address, [ALLOW, step(JUMP, 0)])
				.into_iter()
				.chain(one_of(argument, value_list, [NOTIFY, ALLOW]))
				.collect(),
			Self::Unless { argument, value } => vec![
				step(LOAD, low_word(argument)),
				jump(IF_EQUAL, value, 1, 0),
				NOTIFY,
				ALLOW,
			],
			Self::UnlessNull { argument } => null_test(argument, [ALLOW, NOTIFY]),
			Self::UnlessOneOf {
				argument,
				value_list,
			} => one_of(argument, value_list, [ALLOW, NOTIFY]),
			Self::WhenOneOf {
				argument,
				value_list,
			} => one_of(argument, value_list, [NOTIFY, ALLOW]),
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

fn null_test(argument: usize, [when_null, otherwise]: [sock_filter; 2]) -> Vec<sock_filter> {
	vec![
		step(LOAD, low_word(argument)),
		jump(IF_EQUAL, 0, 0, 3),
		step(LOAD, low_word(argument).saturating_add(WORD)),
		jump(IF_EQUAL, 0, 0, 1),
		when_null,
		otherwise,
	]
}

fn one_of(
	argument: usize,
	value_list: &[u32],
	[when_found, otherwise]: [sock_filter; 2],
) -> Vec<sock_filter> {
	let distance_list = (1..=value_list.len())
		.rev()
		.map(|left| u8::try_from(left).unwrap_or(u8::MAX));
	iter::once(step(LOAD, low_word(argument)))
		.chain(
			value_list
				.iter()
				.zip(distance_list)
				.map(|(value, distance)| jump(IF_EQUAL, *value, distance, 0)),
		)
		.chain([otherwise, when_found])
		.collect()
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
