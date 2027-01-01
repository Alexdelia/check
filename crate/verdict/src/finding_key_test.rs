use std::collections::BTreeSet;

use finding::Finding;

use crate::finding_key;

#[test]
fn every_part_that_a_reader_sees_makes_another_finding() {
	let base = || Finding::error("bad").at("a.py");
	let finding_list = [
		base(),
		base().line(1),
		base().line(1).column(1),
		base().column(1),
		base().coded("1"),
		Finding::error("bad"),
		Finding::error("bad").at("b.py"),
		Finding::error("worse").at("a.py"),
	];
	let key_set: BTreeSet<_> = finding_list.iter().map(finding_key).collect();
	assert_eq!(key_set.len(), finding_list.len());
	assert_eq!(finding_key(&base()), finding_key(&base()));
}
