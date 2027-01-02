use libc::{
	BPF_ABS, BPF_JA, BPF_JEQ, BPF_JGE, BPF_JMP, BPF_JSET, BPF_K, BPF_LD, BPF_RET, BPF_W,
	SECCOMP_RET_ALLOW, SECCOMP_RET_USER_NOTIF, sock_filter,
};

use crate::filter::{Condition, MARK, Machine, Rule, code};

const FOREIGN: u32 = 0x4000_0000;
const ONE: u32 = 0xc000_003e;
const OTHER: u32 = 0x4000_0003;

fn answer(code_list: &[sock_filter], data: &[u32]) -> (u32, usize) {
	let mut step_count: usize = 0;
	let mut at: usize = 0;
	let mut held = 0;
	loop {
		step_count = step_count.saturating_add(1);
		let step = code_list[at];
		let jump = |is_true: bool| usize::from(if is_true { step.jt } else { step.jf });
		let distance = match u32::from(step.code) {
			code if code == BPF_LD | BPF_W | BPF_ABS => {
				held = data[usize::try_from(step.k).unwrap().div_euclid(4)];
				0
			}
			code if code == BPF_JMP | BPF_JEQ | BPF_K => jump(held == step.k),
			code if code == BPF_JMP | BPF_JGE | BPF_K => jump(held >= step.k),
			code if code == BPF_JMP | BPF_JSET | BPF_K => jump(held & step.k != 0),
			code if code == BPF_JMP | BPF_JA => usize::try_from(step.k).unwrap(),
			code if code == BPF_RET | BPF_K => return (step.k, step_count),
			code => panic!("unknown code {code}"),
		};
		at = at.saturating_add(distance).saturating_add(1);
	}
}

fn is_told(architecture: u32, number: u32, argument_list: [u64; 6]) -> bool {
	let mut data = vec![number, architecture, 0, 0];
	for argument in argument_list {
		data.extend([
			u32::try_from(argument & 0xffff_ffff).unwrap(),
			u32::try_from(argument >> 32_u32).unwrap(),
		]);
	}
	match answer(&code(&machine_list()), &data).0 {
		SECCOMP_RET_USER_NOTIF => true,
		SECCOMP_RET_ALLOW => false,
		other => panic!("unknown answer {other}"),
	}
}

fn machine(architecture: u32, rule_list: &[(u32, Condition)]) -> Machine {
	Machine {
		architecture,
		foreign_from: FOREIGN,
		rule_list: rule_list
			.iter()
			.map(|(number, condition)| Rule {
				condition: *condition,
				number: *number,
			})
			.collect(),
	}
}

fn machine_list() -> [Machine; 2] {
	let unless = Condition::Unless {
		argument: 2,
		value: 7,
	};
	let when = Condition::When {
		argument: 0,
		value: 22,
	};
	let either = Condition::WhenEither {
		argument: 1,
		value_list: [22, 36],
	};
	let bit = Condition::WhenAnyBit {
		argument: 0,
		unless: 0b1000,
		wanted: 0b0110,
	};
	let own_list = [
		(3, Condition::Always),
		(4, Condition::UnlessNull { argument: 1 }),
		(5, when),
		(6, unless),
		(7, either),
		(9, Condition::Always),
		(10, bit),
	];
	[
		machine(ONE, &own_list),
		machine(OTHER, &[(8, Condition::Always)]),
	]
}

#[test]
fn listed_call_is_told_and_no_other() {
	let told: Vec<u32> = (0..20)
		.filter(|number| is_told(ONE, *number, [1; 6]))
		.collect();
	assert_eq!(told, [3, 4, 6, 9]);
	let told_elsewhere: Vec<u32> = (0..20)
		.filter(|number| is_told(OTHER, *number, [1; 6]))
		.collect();
	assert_eq!(told_elsewhere, [8]);
}

#[test]
fn null_is_let_through_but_no_other_address() {
	assert!(!is_told(ONE, 4, [1, 0, 1, 1, 1, 1]));
	assert!(is_told(ONE, 4, [0, 1, 0, 0, 0, 0]));
	assert!(is_told(ONE, 4, [0, 1 << 32_u32, 0, 0, 0, 0]));
}

#[test]
fn value_of_an_argument_decides() {
	assert!(is_told(ONE, 5, [22, 0, 0, 0, 0, 0]));
	assert!(!is_told(ONE, 5, [23, 0, 0, 0, 0, 0]));
	assert!(!is_told(ONE, 6, [0, 0, 7, 0, 0, 0]));
	assert!(is_told(ONE, 6, [0, 0, 8, 0, 0, 0]));
	for (value, expected) in [(0, false), (22, true), (23, false), (36, true)] {
		assert_eq!(is_told(ONE, 7, [0, value, 0, 0, 0, 0]), expected, "{value}");
	}
}

#[test]
fn bit_of_an_argument_decides() {
	for (value, expected) in [
		(0b0001, false),
		(0b0010, true),
		(0b0101, true),
		(0b1000, false),
		(0b1110, false),
		(0b0010 << 32_u32, false),
	] {
		assert_eq!(
			is_told(ONE, 10, [value, 0, 0, 0, 0, 0]),
			expected,
			"{value:b}"
		);
	}
}

#[test]
fn unknown_machine_and_foreign_number_are_told() {
	assert!(is_told(0, 0, [0; 6]));
	assert!(is_told(ONE, FOREIGN, [0; 6]));
	assert!(is_told(OTHER, FOREIGN + 1, [0; 6]));
	assert!(!is_told(ONE, FOREIGN - 1, [0; 6]));
}

#[test]
fn own_filter_starts_with_a_mark_that_changes_nothing() {
	let first = code(&machine_list())[0];
	assert_eq!((first.k, first.jt, first.jf), (MARK, 0, 0));
}

#[test]
fn call_is_found_in_a_long_list_within_a_few_steps() {
	let number_list: Vec<u32> = (0..100).map(|at| at * 37 % 101 * 3).collect();
	let rule_list: Vec<(u32, Condition)> = number_list
		.iter()
		.map(|number| (*number, Condition::Always))
		.collect();
	let code_list = code(&[machine(ONE, &rule_list)]);
	for number in 0..310 {
		let (told, step_count) = answer(&code_list, &[number, ONE]);
		assert_eq!(
			told == SECCOMP_RET_USER_NOTIF,
			number_list.contains(&number),
			"{number}"
		);
		assert!(step_count < 30, "{number}: {step_count}");
	}
}
