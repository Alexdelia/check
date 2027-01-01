use reach::{EarlierProgram, ReachGraph};

use crate::compiled::Workshop;
use crate::linked_file::{LinkedFile, Linker};

const SOURCE: &str = "
#[inline(never)] fn far() -> u32 { std::hint::black_box(1) }
#[inline(never)] fn near() -> u32 { far() + std::hint::black_box(10) }
#[test] fn calls() { assert_eq!(near(), 11); }
#[test] fn stands_alone() {}
";

fn cause_map(edit_list: &[(&str, &str)]) -> [Option<String>; 2] {
	let workshop = Workshop::new();
	let mut edited = SOURCE.to_owned();
	for (from, to) in edit_list {
		edited = edited.replace(from, to);
	}
	let linked = |source: &str| Linker::Gnu.link(&[&workshop.tests(source, &[])], &[]);
	let before_file: LinkedFile = linked(SOURCE);
	let before_program = before_file.program();
	let before =
		ReachGraph::new(&before_file.link, &before_program, &before_file.table_list).unwrap();
	let earlier = EarlierProgram {
		mark_list: before.mark_list(),
		whole: before.program_reach(None).unwrap().whole,
	};
	let after_file = linked(&edited);
	let after_program = after_file.program();
	let after = ReachGraph::new(&after_file.link, &after_program, &after_file.table_list).unwrap();
	let mut found = after.program_reach(None).unwrap();
	after.explain(&mut found, &earlier);

	assert_eq!(found.earlier, Some(earlier.whole));
	["calls", "stands_alone"].map(|name| found.test_map[name].cause.clone())
}

#[test]
fn cause_is_the_nearest_changed_function() {
	let near = ("box(10)", "box(20)");
	let far = ("box(1)", "box(2)");

	assert_eq!(cause_map(&[far]), [Some("case::far".to_owned()), None]);
	assert_eq!(cause_map(&[near]), [Some("case::near".to_owned()), None]);
	assert_eq!(
		cause_map(&[near, far]),
		[Some("case::near".to_owned()), None]
	);
}
