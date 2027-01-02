use object::{LinkedProgram, PlacedName, PlacedSection};

use crate::linker_name::is_made_by_linker;

fn is_made(name: &str, address: u64, size: u64) -> bool {
	let section = |start, title| PlacedSection {
		address: start,
		content: &[],
		name: title,
		size: 0x10,
	};
	let program = LinkedProgram {
		section_list: vec![section(0x1000, b".text"), section(0x1010, b"items")],
		..LinkedProgram::default()
	};
	let place = PlacedName {
		address,
		file: None,
		is_hidden: false,
		is_local: false,
		name: name.as_bytes(),
		size,
	};
	is_made_by_linker(&program, &place)
}

#[test]
fn name_of_the_linker_is_told_by_its_place() {
	for (name, address) in [
		("etext", 0x1010),
		("_etext", 0x1010),
		("edata", 0x1020),
		("end", 0x1030),
		("__executable_start", 0),
		("__start_items", 0x1010),
		("__stop_items", 0x1020),
		("_DYNAMIC", 0x1004),
	] {
		assert!(is_made(name, address, 0), "{name}");
	}
	for (name, address, size) in [
		("end", 0x1004, 0),
		("end", 0x1010, 4),
		("value", 0x1010, 0),
		("__start_items", 0x1000, 0),
		("__start_items", 0x1010, 4),
		("__stop_items", 0x1010, 0),
		("__start_engine", 0x1000, 0),
		("__stop_engine", 0x1010, 0),
	] {
		assert!(!is_made(name, address, size), "{name} {address:x} {size}");
	}
}
