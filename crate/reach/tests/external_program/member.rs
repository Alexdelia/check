use crate::compiled::{Workshop, changed, reach};

const LIBRARY: &str = "
pub mod base {
	use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
	pub static LEVEL: AtomicU32 = AtomicU32::new(0);
	#[inline(never)] pub fn level() -> u32 { LEVEL.load(Relaxed) }
}
pub mod raising {
	extern \"C\" fn raise() { super::base::LEVEL.store(7, std::sync::atomic::Ordering::Relaxed); }
	std::arch::global_asm!(
		\".pushsection .init_array,\\\"aw\\\",@init_array\", \".quad {raise}\", \".popsection\",
		raise = sym raise
	);
	#[inline(never)] pub fn other() -> i32 { std::hint::black_box(2) }
}
";
const TEST: &str = "
unsafe extern \"C\" { fn run() -> i32; safe fn other() -> i32; }
fn keep() -> i32 { other() }
#[test] fn calls_run() { assert_eq!(unsafe { run() }, 0); }
#[test] fn second() { assert_eq!(2, std::hint::black_box(2)); }
";

fn other_member_is_seen(first: &str, second: &str) {
	let workshop = Workshop::new();
	let archive = workshop.archive("part", &[("first", first), ("second", second)]);
	let edited = TEST.replace("black_box(2)", "black_box(keep())");
	let before = reach(&[&workshop.tests(TEST, &[]), &archive]);
	let after = reach(&[&workshop.tests(&edited, &[]), &archive]);

	assert!(
		before.root != after.root || changed(&before, &after).contains("calls_run"),
		"{first}"
	);
}

#[test]
fn member_that_a_test_newly_pulls_counts_for_a_weak_reference() {
	other_member_is_seen(
		"extern int hook(void) __attribute__((weak));
		int run(void) { return hook ? hook() : 0; }",
		"int hook(void) { return 1; } int other(void) { return 2; }",
	);
}

#[test]
fn member_that_a_test_newly_pulls_counts_for_a_weak_definition() {
	other_member_is_seen(
		"__attribute__((weak, noinline)) int hook(void) { return 0; }
		int run(void) { return hook(); }",
		"int hook(void) { return 1; } int other(void) { return 2; }",
	);
}

#[test]
fn member_that_a_test_newly_pulls_counts_for_its_constructor() {
	other_member_is_seen(
		"int seen; int run(void) { return seen; }",
		"extern int seen;
		__attribute__((constructor)) static void first(void) { seen = 1; }
		int other(void) { return 2; }",
	);
}

#[test]
fn member_that_a_test_newly_pulls_through_another_one_counts() {
	let workshop = Workshop::new();
	let archive = workshop.archive(
		"part",
		&[
			("first", "int seen; int run(void) { return seen; }"),
			(
				"second",
				"int inner(void); int other(void) { return inner(); }",
			),
			(
				"third",
				"extern int seen;
				__attribute__((constructor)) static void first(void) { seen = 1; }
				int inner(void) { return 2; }",
			),
		],
	);
	let edited = TEST.replace("black_box(2)", "black_box(keep())");

	assert_ne!(
		reach(&[&workshop.tests(TEST, &[]), &archive]).root,
		reach(&[&workshop.tests(&edited, &[]), &archive]).root
	);
}

#[test]
fn module_of_a_crate_that_a_test_newly_pulls_counts_for_its_start_section() {
	let workshop = Workshop::new();
	let library = workshop.library("part", LIBRARY, &["-Ccodegen-units=16"]);
	let source = "
#[test] fn level() { assert_eq!(part::base::level(), 0); }
#[test] fn second() { assert_eq!(2, std::hint::black_box(2)); }
";
	let after = source.replace("black_box(2)", "black_box(part::raising::other())");
	let root = |text: &str| {
		let test = workshop.tests(text, &["--extern=part=libpart.rlib"]);
		reach(&[&test, &library]).root
	};

	assert_ne!(root(source), root(&after));
}

#[test]
fn call_to_a_module_of_a_crate_nothing_depends_on_leaves_the_root_equal() {
	let workshop = Workshop::new();
	let library = workshop.library(
		"part",
		"pub mod first { #[inline(never)] pub fn run() -> i32 { std::hint::black_box(0) } }
		pub mod second { #[inline(never)] pub fn other() -> i32 { std::hint::black_box(2) } }",
		&["-Ccodegen-units=16"],
	);
	let source = "
#[test] fn calls_run() { assert_eq!(part::first::run(), 0); }
#[test] fn second() { assert_eq!(2, std::hint::black_box(2)); }
";
	let edited = source.replace("black_box(2)", "black_box(part::second::other())");
	let reach_of = |text: &str| {
		let test = workshop.tests(text, &["--extern=part=libpart.rlib"]);
		reach(&[&test, &library])
	};
	let before = reach_of(source);
	let after = reach_of(&edited);

	assert_eq!(before.root, after.root);
	assert!(!changed(&before, &after).contains("calls_run"));
}

#[test]
fn member_that_holds_a_name_of_the_c_library_counts_when_newly_pulled() {
	let workshop = Workshop::new();
	let archive = workshop.archive(
		"part",
		&[(
			"part",
			"char *getenv(const char *name) { return name[0] == 'L' ? \"seven\" : 0; }
			int other(void) { return 2; }",
		)],
	);
	let source = "
unsafe extern \"C\" { safe fn other() -> i32; }
fn keep() -> i32 { other() }
#[test] fn level() { assert!(std::env::var(\"LEVEL\").is_err()); }
#[test] fn second() { assert_eq!(2, std::hint::black_box(2)); }
";
	let edited = source.replace("black_box(2)", "black_box(keep())");

	assert_ne!(
		reach(&[&workshop.tests(source, &[]), &archive]).root,
		reach(&[&workshop.tests(&edited, &[]), &archive]).root
	);
}
