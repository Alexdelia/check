use crate::test_support::{ObjectFile, sample_object, sample_program};
use crate::{LinkedProgram, PlacedName, Print, SlotTarget, Unreadable, linked_program};

fn slot_list(change: impl FnOnce(&mut ObjectFile)) -> Result<Vec<String>, Unreadable> {
	let mut file = sample_program();
	change(&mut file);
	linked_program(&file.bytes()).map(|program| {
		program
			.slot_list
			.iter()
			.map(|slot| match slot.target {
				SlotTarget::Address(address) => format!("{address:x}"),
				SlotTarget::Import(name) => String::from_utf8(name.to_vec()).unwrap(),
			})
			.collect()
	})
}

fn told<Answer>(answer: impl FnOnce(&LinkedProgram<'_>) -> Answer) -> Answer {
	answer(&linked_program(&sample_program().bytes()).unwrap())
}

#[test]
fn names_are_placed_with_their_file_and_without_their_version() {
	let name = |address, file, is_local, name| PlacedName {
		address,
		file,
		is_hidden: false,
		is_local,
		name,
		size: 0,
	};

	told(|program| {
		assert!(program.has_name_table);
		assert_eq!(
			program.name_list,
			[
				name(0x1000, Some(&b"one.c"[..]), true, &b"first"[..]),
				name(0x1008, None, true, b"hidden"),
				name(0x1010, None, false, b"puts"),
			]
		);
	});
}

#[test]
fn slots_are_in_order_without_the_empty_ones() {
	assert_eq!(slot_list(|_| {}).unwrap(), ["1008", "1000"]);
}

#[test]
fn relocation_wins_over_what_is_written_in_its_slot() {
	let with = |kind, symbol, addend| {
		slot_list(|file| {
			file.section_list[1].relocation_list = vec![(0x2008, kind, symbol, addend)];
		})
	};

	assert_eq!(with(8, 0, 0x1018).unwrap(), ["1008", "1018", "1000"]);
	assert_eq!(with(1, 5, 4).unwrap(), ["1008", "1014", "1000"]);
	assert_eq!(with(1, 6, 0).unwrap(), ["1008", "absent", "1000"]);
	assert_eq!(with(200, 0, 0), Err(Unreadable::UnknownRelocation(200)));
}

#[test]
fn print_is_found_at_its_address_only() {
	let print = Print::new(&[8, 9, 10], Vec::new(), 3);

	told(|program| {
		assert!(program.holds(&print, 0x1008));
		for address in [0, 0x1007, 0x101f, 0x1020, 0x2000, u64::MAX] {
			assert!(!program.holds(&print, address), "{address:x}");
		}
		assert!(program.holds(&Print::default(), 0));
	});
}

#[test]
fn object_is_no_program() {
	assert_eq!(
		linked_program(&sample_object().bytes()),
		Err(Unreadable::Broken)
	);
	assert_eq!(linked_program(b"text"), Err(Unreadable::NotElf));
}

#[test]
fn names_shared_with_the_libraries_are_told_apart() {
	told(|program| {
		assert_eq!(program.adopted_list, [&b"moved"[..]]);
		assert_eq!(program.exported_list, [&b"shown"[..]]);
		assert!(program.imported_set.iter().eq(&[&b"asked"[..]]));
	});
}
