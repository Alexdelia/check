use std::collections::BTreeSet;

use crate::architecture::{Architecture, call_list, machine_list};
use crate::call::Call;

const EVERY: [Architecture; 3] = [
	Architecture::Aarch64,
	Architecture::I386,
	Architecture::X8664,
];

#[test]
fn every_call_has_1_name_and_1_number_for_each_machine() {
	let name_list: Vec<&str> = call_list().map(Call::name).collect();
	let name_set: BTreeSet<&str> = name_list.iter().copied().collect();
	assert_eq!(name_list.len(), name_set.len());
	for architecture in EVERY {
		let number_list: Vec<u32> = call_list()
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
	for (machine, architecture) in machine_list(&EVERY).iter().zip(EVERY) {
		assert_eq!(Architecture::of(machine.architecture), Some(architecture));
	}
	assert_eq!(Architecture::of(0), None);
}
