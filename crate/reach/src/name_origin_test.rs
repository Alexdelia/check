use object::{LinkedProgram, SlotTarget, StartSlot};

use crate::test_support::{Row, program, table};
use crate::{Link, Undecided, program_reach};

const KNOWN: Row = Row::new("begin", "known", &[]);
const MAIN: Row = Row::new("main", "main", &["begin"]);

fn told(
	link: &Link,
	held_list: &[(&'static str, &'static str)],
	has_slot: bool,
) -> Result<(), Undecided> {
	let held = program(&[&[("main", "main")], held_list].concat());
	let slot_list = held
		.name_list
		.iter()
		.skip(1)
		.filter(|_| has_slot)
		.map(|place| StartSlot {
			section: b".init_array",
			target: SlotTarget::Address(place.address),
		})
		.collect();
	let program = LinkedProgram {
		needed_list: vec![b"libc.so.6"],
		slot_list,
		..held
	};
	program_reach(link, &program, &[table(&[MAIN])], None).map(drop)
}

fn knowing() -> Link {
	Link {
		known_list: vec![table(&[KNOWN])],
		..Link::default()
	}
}

fn unknown(name: &str) -> Result<(), Undecided> {
	Err(Undecided::UnknownFunction(name.to_owned()))
}

#[test]
fn start_function_that_nobody_gave_is_undecided() {
	let with = |link: &Link, name, content| told(link, &[(name, content)], true);

	assert_eq!(with(&Link::default(), "frame_dummy", "any"), Ok(()));
	assert_eq!(with(&Link::default(), "set", "any"), unknown("set"));
	assert_eq!(with(&knowing(), "begin", "known"), Ok(()));
	assert_eq!(with(&knowing(), "begin", "other"), unknown("begin"));
}

#[test]
fn name_is_known_only_when_every_place_of_it_holds_the_known_content() {
	let with = |held_list| told(&knowing(), held_list, false);

	assert_eq!(with(&[("begin", "known")]), Ok(()));
	assert_eq!(with(&[("begin", "other")]), unknown("begin"));
	assert_eq!(with(&[("begin", "known and more")]), unknown("begin"));
	assert_eq!(
		with(&[("begin", "known"), ("begin", "other")]),
		unknown("begin")
	);
}
