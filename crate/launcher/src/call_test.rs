use std::collections::BTreeSet;

use listener::Condition;

use crate::architecture::{Architecture, call_list, machine_list};
use crate::call::Call;
use crate::extent::Extent;

const EVERY: [Architecture; 3] = [
	Architecture::Aarch64,
	Architecture::I386,
	Architecture::X8664,
];

#[test]
fn every_call_has_1_name_and_1_number_for_each_machine() {
	let name_list: Vec<&str> = call_list(Extent::Usual).map(Call::name).collect();
	let name_set: BTreeSet<&str> = name_list.iter().copied().collect();
	assert_eq!(name_list.len(), name_set.len());
	for architecture in EVERY {
		let number_list: Vec<u32> = call_list(Extent::Usual)
			.filter_map(|call| call.number(architecture))
			.collect();
		let number_set: BTreeSet<u32> = number_list.iter().copied().collect();
		assert_eq!(number_list.len(), number_set.len(), "{architecture:?}");
		for number in number_list {
			let found = architecture
				.call(number)
				.and_then(|call| call.number(architecture));
			assert_eq!(found, Some(number));
		}
	}
}

#[test]
fn processor_decides_which_machines_are_watched() {
	assert_eq!(
		Architecture::list("x86_64"),
		[Architecture::X8664, Architecture::I386]
	);
	assert_eq!(Architecture::list("aarch64"), [Architecture::Aarch64]);
	assert_eq!(Architecture::list("riscv64"), []);
	for (machine, architecture) in machine_list(&EVERY, Extent::Usual).iter().zip(EVERY) {
		assert_eq!(Architecture::of(machine.architecture), Some(architecture));
	}
	assert_eq!(Architecture::of(0), None);
}

fn rule_list(extent: Extent) -> Vec<(u32, Condition)> {
	machine_list(&[Architecture::X8664], extent)
		.iter()
		.flat_map(|machine| &machine.rule_list)
		.map(|rule| (rule.number, rule.condition))
		.collect()
}

#[test]
fn only_a_mark_adds_a_call_and_only_for_the_error_text() {
	let usual = rule_list(Extent::Usual);
	let marked = rule_list(Extent::Marked);
	let text = Condition::When {
		argument: 0,
		value: 2,
	};
	assert!(usual.iter().all(|(number, _)| *number != 1));
	assert_eq!(marked, [usual, vec![(1, text)]].concat());
}

#[test]
fn only_a_divided_command_tells_who_adopts_orphans_and_what_a_child_shares() {
	let usual = rule_list(Extent::Usual);
	let changed_list: Vec<(u32, Condition)> = rule_list(Extent::Divided)
		.into_iter()
		.filter(|rule| !usual.contains(rule))
		.collect();
	let expected = Condition::WhenEither {
		argument: 0,
		value_list: [22, 36],
	};
	let shares = Condition::WhenAnyBit {
		argument: 0,
		unless: 0x0001_0000,
		wanted: 0x8400,
	};
	assert_eq!(
		changed_list,
		[(157, expected), (56, shares), (435, Condition::Always)]
	);
	assert_eq!(rule_list(Extent::Divided).len(), usual.len() + 2);
}

#[test]
fn filter_of_a_usual_command_is_the_one_it_always_was() {
	let text = format!("{list:?}", list = machine_list(&EVERY, Extent::Usual));
	let fingerprint = text.bytes().fold(0_u64, |known, byte| {
		known.wrapping_mul(1_000_003).wrapping_add(u64::from(byte))
	});
	assert_eq!(fingerprint, 17_538_438_171_553_585_656);
}
