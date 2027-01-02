use std::iter;

use object::{LinkedProgram, PlacedName};

use crate::test_support::{Row, program, table};
use crate::{Link, Undecided, program_reach};

const MAIN: Row = Row::new("main", "main", &["value", "floorf", "__umodti3"]);

fn shared(held_list: &[(&'static str, &'static str)]) -> LinkedProgram<'static> {
	LinkedProgram {
		needed_list: vec![b"libc.so.6"],
		..program(held_list)
	}
}

fn told(program: &LinkedProgram<'_>) -> Result<(), Undecided> {
	program_reach(&Link::default(), program, &[table(&[MAIN])], None).map(drop)
}

fn unknown(name: &str) -> Result<(), Undecided> {
	Err(Undecided::UnknownFunction(name.to_owned()))
}

#[test]
fn held_name_that_no_read_file_defines_is_undecided() {
	let held = shared(&[("main", "main"), ("value", "other")]);

	assert_eq!(told(&held), unknown("value"));
	for name in ["floorf", "__umodti3"] {
		let mut program = shared(&[("main", "main"), (name, "other")]);
		assert_eq!(told(&program), unknown(name));
		program.name_list[1].is_hidden = true;
		assert_eq!(told(&program), Ok(()), "{name}");
	}
	let unasked = shared(&[("main", "main"), ("unasked", "other")]);
	assert_eq!(told(&unasked), Ok(()));
	assert_eq!(
		told(&LinkedProgram {
			needed_list: Vec::new(),
			..held
		}),
		Ok(())
	);
}

#[test]
fn held_name_that_is_only_wished_for_is_undecided_too() {
	let wishing = table(&[Row::new("main", "main", &["?value"])]);
	let program = shared(&[("main", "main"), ("value", "other")]);

	assert_eq!(
		program_reach(&Link::default(), &program, &[wishing], None).map(drop),
		unknown("value")
	);
}

#[test]
fn name_of_a_shared_library_is_known() {
	let held = || shared(&[("main", "main"), ("value", "other")]);

	assert_eq!(
		told(&LinkedProgram {
			imported_set: iter::once(&b"value"[..]).collect(),
			..held()
		}),
		Ok(())
	);
	let mut copied = held();
	let place = PlacedName {
		name: b"alias",
		..copied.name_list[1]
	};
	copied.name_list.push(place);
	copied.adopted_list = vec![b"alias"];
	copied.exported_list = vec![b"value"];
	assert_eq!(told(&copied), Ok(()));
}

#[test]
fn name_a_shared_library_can_take_is_undecided_when_no_read_file_defines_it() {
	let with = |name: &'static str| {
		told(&LinkedProgram {
			exported_list: vec![name.as_bytes()],
			..shared(&[("main", "main")])
		})
	};

	assert_eq!(with("who"), unknown("who"));
	assert_eq!(with("main"), Ok(()));
}
