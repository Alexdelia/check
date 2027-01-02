use object::{LinkedProgram, PlacedName, PlacedSection};

const PLACE_STEP: u64 = 0x1000;

pub(crate) fn program(held_list: &[(&'static str, &'static str)]) -> LinkedProgram<'static> {
	let mut found = LinkedProgram {
		has_name_table: true,
		..LinkedProgram::default()
	};
	for (at, (name, content)) in (1..).zip(held_list) {
		let address = PLACE_STEP.strict_mul(at);
		let size = u64::try_from(content.len()).unwrap();
		found.name_list.push(PlacedName {
			address,
			file: None,
			is_hidden: false,
			is_local: false,
			name: name.as_bytes(),
			size,
		});
		found.section_list.push(PlacedSection {
			address,
			content: content.as_bytes(),
			name: b".text",
			size,
		});
	}
	found
}
