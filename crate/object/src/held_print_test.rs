use crate::{Aim, AtomTable, LinkedProgram, PlacedSection, Print};

const CODE: [u8; 8] = [0x90, 0, 0, 0x10, 0, 0, 0, 0xc3];

fn program<'content>(code: &'content [u8], data: &'content [u8]) -> LinkedProgram<'content> {
	let section = |address, content, size| PlacedSection {
		address,
		content,
		name: b"part",
		size,
	};
	LinkedProgram {
		section_list: vec![
			section(0x1000, code, 8),
			section(0x1010, data, 8),
			section(0x1020, &[], 0x10),
		],
		thread_gap: 0x1030..0x1038,
		..LinkedProgram::default()
	}
}

#[test]
fn place_an_instruction_points_to_is_compared_with_its_own_data() {
	let data = [0, 0, 0, 0, 1, 2, 3, 4];
	let table = |content: &[u8]| AtomTable {
		print_list: vec![Print::new(content, Vec::new(), 4)],
		..AtomTable::default()
	};
	let holds = |aim: Aim, content: &[u8]| {
		let print = Print {
			aim_list: vec![aim],
			..Print::default()
		};
		program(&CODE, &data).holds_what_it_aims_at(&table(content), &print, 0x1000)
	};
	let relative = Aim {
		at: 3,
		is_relative: true,
		print: 0,
		shift: 0_u64.wrapping_sub(1),
	};
	let absolute = Aim {
		is_relative: false,
		shift: 0_u64.wrapping_sub(0x1004),
		..relative
	};

	for aim in [relative, absolute] {
		assert!(holds(aim, &[1, 2, 3, 4]), "{aim:?}");
		assert!(!holds(aim, &[1, 2, 3, 5]), "{aim:?}");
		assert!(!holds(Aim { print: 1, ..aim }, &[1, 2, 3, 4]), "{aim:?}");
		assert!(!holds(Aim { at: 6, ..aim }, &[1, 2, 3, 4]), "{aim:?}");
	}
}

#[test]
fn blank_variable_is_held_only_where_nothing_but_zero_stands() {
	let data = [0, 0, 0, 0, 1, 0, 0, 0];
	let holds = |size, address| program(&CODE, &data).holds(&Print::blank(size), address);

	for (size, address) in [(4, 0x1010), (8, 0x1020), (4, 0x1034), (0, 0x1014)] {
		assert!(holds(size, address), "{size} {address:x}");
	}
	for (size, address) in [(5, 0x1010), (4, 0x1014), (4, 0x1016), (4, 0x1038), (4, 0)] {
		assert!(!holds(size, address), "{size} {address:x}");
	}
}
