use std::collections::BTreeSet;

use object::AtomTable;
use reach::{FlagMap, ProgramReach};

use crate::compiled::{Workshop, changed, set};
use crate::linked_file::Linker;

const FLAG_LIST: [&str; 5] = [
	"-Cpasses=sancov-module",
	"-Cllvm-args=-sanitizer-coverage-level=1",
	"-Cllvm-args=-sanitizer-coverage-inline-bool-flag",
	"-Cllvm-args=-sanitizer-coverage-pc-table",
	"-Csymbol-mangling-version=v0",
];
const SOURCE: &str = "
#[inline(never)] fn far(n: u32) -> u32 { if std::hint::black_box(n) > 5 { 1 } else { 2 } }
#[inline(never)] fn near(n: u32) -> u32 { far(n) * 7 }
#[test] fn calls() { assert_eq!(near(9), 7); }
#[test] fn stands_alone() { assert_eq!(std::hint::black_box(1), 1); }
";

fn flag_map(table: &AtomTable) -> FlagMap {
	let name_list = table
		.definition_list
		.iter()
		.filter(|definition| table.atom_list[usize::try_from(definition.atom).unwrap()].is_flagged)
		.map(|definition| vec![table.text(definition.name).to_vec()])
		.collect();
	FlagMap { name_list }
}

fn reach(source: &str, option_list: &[&str]) -> ProgramReach {
	let test = Workshop::new().tests(source, option_list);
	let flag = flag_map(&test.table);
	Linker::Gnu
		.link(&[&test], &[])
		.decided(Some(&flag))
		.unwrap()
}

fn entry_changed(before: &ProgramReach, after: &ProgramReach) -> BTreeSet<String> {
	before
		.entry_list
		.iter()
		.filter(|entry| !after.entry_list.contains(entry))
		.map(|entry| entry.label.clone())
		.collect()
}

#[test]
fn only_the_changed_function_has_another_entry_hash() {
	let before = reach(SOURCE, &FLAG_LIST);
	let after = reach(&SOURCE.replace("{ 1 }", "{ 3 }"), &FLAG_LIST);
	let entry_set = entry_changed(&before, &after);

	assert!(before.entry_list.len() >= 4, "{before:?}");
	assert_eq!(entry_set.len(), 1);
	assert!(entry_set.iter().all(|label| label.ends_with("4case3far")));
	assert_eq!(changed(&before, &after), set(&["calls"]));
	assert_eq!(
		before.test_map["calls"].descriptor,
		after.test_map["calls"].descriptor
	);
}

#[test]
fn counters_of_flags_and_coverage_do_not_count() {
	let coverage = [&FLAG_LIST[..], &["-Cinstrument-coverage"]].concat();
	let longer =
		format!("pub fn unused(n: u32) -> u32 {{ if n > 3 {{ 5 }} else {{ 6 }} }}{SOURCE}");
	let before = reach(SOURCE, &coverage);
	let after = reach(&longer, &coverage);

	assert_eq!(entry_changed(&before, &after), set(&[]));
	assert_eq!(changed(&before, &after), set(&[]));
	assert_eq!(before.root, after.root);
	assert_eq!(before.whole, after.whole);
}
