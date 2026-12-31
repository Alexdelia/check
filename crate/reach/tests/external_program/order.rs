use std::sync::Arc;

use object::AtomTable;

use crate::compiled::{Workshop, changed, reach};

const TEST: &str = "
unsafe extern \"C\" { safe fn first() -> i32; safe fn second() -> i32; safe fn limit() -> i32; }
fn keep() -> i32 { first() }
#[test] fn a_direct() { assert_eq!(1, std::hint::black_box(1)); }
#[test] fn calls_limit() { assert_eq!(limit(), 2); }
#[test] fn calls_second() { assert_eq!(second(), 2); }
";

fn earlier_member_is_seen(first: &str, second: &str) -> bool {
	let workshop = Workshop::new();
	let archive: Arc<AtomTable> = workshop.archive("part", &[("first", first), ("second", second)]);
	let edited = TEST.replace("black_box(1)", "black_box(keep())");
	let before = reach(&[&workshop.tests(TEST, &[]), &archive]);
	let after = reach(&[&workshop.tests(&edited, &[]), &archive]);
	before.root != after.root || changed(&before, &after).contains("calls_limit")
}

#[test]
fn weak_definition_that_a_test_newly_pulls_first_counts() {
	assert!(earlier_member_is_seen(
		"__attribute__((weak, noinline)) int hook(void) { return 1; }
		int first(void) { return 1; }",
		"int first(void);
		__attribute__((weak, noinline)) int hook(void) { return 2; }
		int second(void) { return first() + 1; }
		int limit(void) { return hook(); }",
	));
}

#[test]
fn constructors_that_a_test_newly_pulls_in_another_order_count() {
	assert!(earlier_member_is_seen(
		"extern int seen;
		__attribute__((constructor)) static void set(void) { seen = 1; }
		int first(void) { return 1; }",
		"int first(void); int seen;
		__attribute__((constructor)) static void set(void) { seen = 2; }
		int second(void) { return first() + 1; }
		int limit(void) { return seen; }",
	));
}

#[test]
fn members_without_a_say_in_the_order_leave_the_root_equal() {
	assert!(!earlier_member_is_seen(
		"int first(void) { return 1; }",
		"int first(void);
		int second(void) { return first() + 1; }
		int limit(void) { return 2; }",
	));
}
