use crate::compiled::{Workshop, changed, reach, set};

const SOURCE: &str = "
#[inline(never)] fn helper(n: u32) -> u32 { std::hint::black_box(n) + 1 }
#[test] fn adds() { assert_eq!(helper(2), 3); }
#[test] fn stands_alone() { assert_eq!(std::hint::black_box(1), 1); }
";

#[test]
fn unused_function_changes_no_test_and_a_moved_line_does() {
	let workshop = Workshop::new();
	let before = reach(&[&workshop.tests(SOURCE, &[])]);
	let longer = format!("{SOURCE}pub fn unused(n: u32) -> u32 {{ helper(n) + 5 }}\n");
	let moved = SOURCE.replace("#[test] fn adds", "\n#[test] fn adds");

	assert_eq!(
		changed(&before, &reach(&[&workshop.tests(&longer, &[])])),
		set(&[])
	);
	assert_eq!(
		changed(&before, &reach(&[&workshop.tests(&moved, &[])])),
		set(&["adds", "stands_alone"])
	);
}

#[test]
fn equal_builds_have_an_equal_reach() {
	let built = || {
		let workshop = Workshop::new();
		let source = "pub fn text(n: u32) -> String { format!(\"{n}\") }";
		let library = workshop.library("part", source, &["-Ccodegen-units=16"]);
		let user = "#[test] fn tells() { assert_eq!(part::text(4), \"4\"); }";
		let test = workshop.tests(user, &["--extern=part=libpart.rlib"]);
		reach(&[&test, &library])
	};

	assert_eq!(built(), built());
}

#[test]
fn harness_alone_changes_neither_root_nor_start() {
	let workshop = Workshop::new();
	let caught = "
struct Loud; impl Drop for Loud { fn drop(&mut self) { std::hint::black_box(1); } }
#[test] fn unwinds() { let _loud = Loud; std::hint::black_box(3); assert!(std::env::args().count() > 0); }
";
	let before = reach(&[&workshop.tests(&format!("{SOURCE}{caught}"), &[])]);
	let added = format!("{SOURCE}{caught}#[test] fn new() {{}}\n");
	let after = reach(&[&workshop.tests(&added, &[])]);

	assert_eq!(before.root, after.root);
	assert_eq!(before.main, after.main);
	assert!(
		before
			.test_map
			.iter()
			.all(|(name, test)| after.test_map[name] == *test)
	);
}
