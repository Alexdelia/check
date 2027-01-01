use crate::test_support::{ObjectFile, sample_object};
use crate::{AtomKind, AtomTable, Binding, Digest, Target, Unreadable, object_table};

fn own(table: &AtomTable, name: &str) -> Digest {
	let definition = table
		.definition_list
		.iter()
		.find(|definition| table.text(definition.name) == name.as_bytes())
		.unwrap();
	assert_eq!(definition.binding, Binding::Strong);
	table.atom_list[usize::try_from(definition.atom).unwrap()].own
}

fn table(change: impl FnOnce(&mut ObjectFile)) -> AtomTable {
	let mut file = sample_object();
	change(&mut file);
	object_table(&file.bytes()).unwrap()
}

#[test]
fn call_to_an_undefined_function_keeps_its_name() {
	let found = table(|_| {});

	let [Target::Name(name)] = *found.target_list(0) else {
		panic!("{targets:?}", targets = found.target_list(0));
	};
	assert_eq!(found.text(name), b"missing");
	assert_eq!(found.name(name), Some(Digest::of(b"missing")));
	assert_eq!(found.atom_list[0].kind, AtomKind::Code);
	assert!(!found.atom_list[0].is_harness);
}

#[test]
fn every_part_of_an_atom_counts() {
	let before = own(&table(|_| {}), "caller");
	let change_list: [fn(&mut ObjectFile); 8] = [
		|file| file.section_list[0].content[3] = 1,
		|file| file.section_list[0].align = 16,
		|file| file.section_list[0].relocation_list[0].0 = 2,
		|file| file.section_list[0].relocation_list[0].1 = 2,
		|file| file.section_list[0].relocation_list[0].3 = -5,
		|file| file.section_list[0].relocation_list[1].3 = 0,
		|file| file.section_list[4].content[29] = 1,
		|file| file.section_list[4].content[9] = 7,
	];
	for (at, change) in change_list.into_iter().enumerate() {
		assert_ne!(own(&table(change), "caller"), before, "change {at}");
	}
}

#[test]
fn string_counts_only_for_the_atom_that_points_to_it() {
	let before = table(|_| {});
	let other = table(|file| file.section_list[2].content[0] = b'f');
	let used = table(|file| file.section_list[2].content[6] = b'a');

	assert_eq!(own(&other, "caller"), own(&before, "caller"));
	assert_ne!(own(&used, "caller"), own(&before, "caller"));
	assert_eq!(own(&used, "table"), own(&before, "table"));
}

#[test]
fn alignment_a_neighbour_asked_for_does_not_count() {
	let after = table(|file| file.section_list[2].align = 8);

	assert_eq!(own(&after, "caller"), own(&table(|_| {}), "caller"));
}

#[test]
fn local_target_counts_through_the_table_that_leads_to_it() {
	let before = table(|_| {});
	let after = table(|file| file.section_list[1].content[0] = 0xc3);

	assert_ne!(own(&after, "table"), own(&before, "table"));
	assert_eq!(own(&after, "caller"), own(&before, "caller"));
}

#[test]
fn unknown_content_is_refused() {
	let refused = |change: fn(&mut ObjectFile)| {
		let mut file = sample_object();
		change(&mut file);
		object_table(&file.bytes()).unwrap_err()
	};
	let with_byte = |at: usize, value: u8| {
		let mut file = sample_object().bytes();
		file[at] = value;
		object_table(&file).unwrap_err()
	};

	assert_eq!(object_table(b"text"), Err(Unreadable::NotElf));
	assert_eq!(object_table(b"\x7fELF"), Err(Unreadable::Broken));
	assert_eq!(with_byte(4, 1), Unreadable::OtherMachine);
	assert_eq!(with_byte(5, 2), Unreadable::OtherMachine);
	assert_eq!(with_byte(0x12, 0xb7), Unreadable::OtherMachine);
	assert_eq!(with_byte(0x10, 3), Unreadable::Broken);
	assert_eq!(
		refused(|file| file.section_list[0].relocation_list[0].1 = 200),
		Unreadable::UnknownRelocation(200)
	);
	assert_eq!(
		refused(|file| file.symbol_list[3].0 = "__gnu_lto_slim"),
		Unreadable::LinkTimeCode
	);
}

#[test]
fn function_moved_to_another_object_leaves_its_caller_equal() {
	let inside = table(|file| {
		file.section_list[0].relocation_list[0].2 = 7;
		file.symbol_list.push(("shared", 0x12, 2, 0));
	});
	let outside = table(|file| {
		file.section_list[0].relocation_list[0].2 = 7;
		file.symbol_list.push(("shared", 0x10, 0, 0));
	});

	assert_eq!(own(&inside, "caller"), own(&outside, "caller"));
	assert_ne!(inside.target_list(0), outside.target_list(0));
}

#[test]
fn filler_behind_an_unwind_record_does_not_count() {
	let after = table(|file| {
		let unwind = &mut file.section_list[4];
		unwind.content[16] = 16;
		unwind.content.extend([0; 4]);
	});

	assert_eq!(own(&after, "caller"), own(&table(|_| {}), "caller"));
}
