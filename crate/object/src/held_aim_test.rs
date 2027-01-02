use crate::{
	Aim, AimState, AimTarget, AtomTable, Digest, HeldAim, LinkedProgram, PlacedName, PlacedSection,
	Print,
};

const CODE: [u8; 8] = [0x90, 0, 0, 0x10, 0, 0, 0, 0xc3];
const RELATIVE: Aim = Aim {
	at: 3,
	is_relative: true,
	shift: 0_u64.wrapping_sub(1),
	target: AimTarget::Print(0),
};
const ABSOLUTE: Aim = Aim {
	is_relative: false,
	shift: 0_u64.wrapping_sub(0x1004),
	..RELATIVE
};

fn state(name: &'static [u8], section: &'static [u8], table: &AtomTable, aim: &[Aim]) -> AimState {
	let part = |address, content, title| PlacedSection {
		address,
		content,
		name: title,
		size: 8,
	};
	let program = LinkedProgram {
		name_list: vec![PlacedName {
			address: 0x1014,
			file: None,
			is_hidden: false,
			is_local: false,
			name,
			size: 4,
		}],
		section_list: vec![
			part(0x1000, &CODE, b".text"),
			part(0x1010, &[0, 0, 0, 0, 1, 2, 3, 4], section),
		],
		..LinkedProgram::default()
	};
	let print = Print {
		aim_list: aim.to_vec(),
		..Print::default()
	};
	HeldAim::new(&program).state(table, &print, 0x1000)
}

#[test]
fn place_an_instruction_points_to_is_compared_with_its_own_data() {
	let told = |aim: Aim, content: &[u8]| {
		let table = AtomTable {
			print_list: vec![Print::new(content, Vec::new(), 4)],
			..AtomTable::default()
		};
		state(b"value", b".data", &table, &[aim])
	};
	let gone = AimTarget::Print(1);

	for aim in [RELATIVE, ABSOLUTE] {
		assert_eq!(told(aim, &[1, 2, 3, 4]), AimState::Holds);
		assert_eq!(told(aim, &[1, 2, 3, 5]), AimState::Fails);
		assert_eq!(
			told(
				Aim {
					target: gone,
					..aim
				},
				&[1, 2, 3, 4]
			),
			AimState::Fails
		);
		assert_eq!(told(Aim { at: 6, ..aim }, &[1, 2, 3, 4]), AimState::Fails);
	}
}

#[test]
fn place_an_instruction_points_to_is_compared_with_the_name_it_asks_for() {
	let table = AtomTable {
		name_list: vec![Digest::of(b"value")],
		print_list: vec![Print::new(&[9], Vec::new(), 1)],
		..AtomTable::default()
	};
	let named = Aim {
		target: AimTarget::Name(0),
		..RELATIVE
	};
	let beside = Aim {
		shift: 0_u64.wrapping_sub(0x101),
		..named
	};
	let told = |name, section, aim_list: &[Aim]| state(name, section, &table, aim_list);

	assert_eq!(told(b"value", b".text", &[named]), AimState::Holds);
	assert_eq!(told(b"other", b".text", &[named]), AimState::Fails);
	assert_eq!(told(b"other", b".plt.sec", &[named]), AimState::Unknown);
	assert_eq!(told(b"value", b".text", &[beside]), AimState::Unknown);
	assert_eq!(told(b"value", b".text", &[]), AimState::Unknown);
	assert_eq!(told(b"value", b".text", &[named, beside]), AimState::Holds);
	assert_eq!(
		told(b"value", b".text", &[named, RELATIVE]),
		AimState::Fails
	);
}
