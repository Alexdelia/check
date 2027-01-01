use crate::compiled::{Workshop, reach};

const LIST: &str = "
extern int __start_items[], __stop_items[];
__attribute__((section(\"items\"), used)) int always = 1;
int count(void) { return __stop_items - __start_items; }
";
const TEST: &str = "
unsafe extern \"C\" { static extra: i32; fn count() -> i32; }
#[test] fn counts() { assert_eq!(unsafe { count() }, 1); }
#[test] fn direct() { assert_eq!(2, std::hint::black_box(2)); }
";
const UNUSED: &str = "
extern int extra; int seen;
__attribute__((constructor)) static void first(void) { seen = extra; }
";

fn root_changes(attribute: &str) -> bool {
	let workshop = Workshop::new();
	let list = workshop.compiled_c("list", LIST);
	let item = format!("__attribute__((section(\"items\"), {attribute})) int extra = 2;");
	let part = workshop.compiled_c("part", &item);
	let edited = TEST.replace("black_box(2)", "black_box(unsafe { extra })");
	let unused = workshop.archive("unused", &[("unused", UNUSED)]);
	let root = |source: &str| {
		let test = workshop.tests(source, &[]);
		reach(&[&test, &list, &part, &unused]).root
	};

	root(TEST) != root(&edited)
}

#[test]
fn row_the_linker_may_drop_counts_with_who_refers_to_it() {
	assert!(root_changes("used"));
	assert!(!root_changes("used, retain"));
}

#[test]
fn row_that_only_a_replaced_function_reads_counts_when_a_test_reads_it() {
	let workshop = Workshop::new();
	let list = workshop.compiled_c("list", LIST);
	let part = workshop.compiled_c(
		"part",
		"__attribute__((section(\"items\"), used)) int extra = 2;",
	);
	let weak = workshop.compiled_c(
		"weak",
		"extern int extra; __attribute__((weak)) int pick(void) { return extra; }",
	);
	let strong = workshop.compiled_c("strong", "int pick(void) { return 5; }");
	let source = "
unsafe extern \"C\" { static extra: i32; fn count() -> i32; fn pick() -> i32; }
#[test] fn counts() { assert_eq!(unsafe { count() }, 1); }
#[test] fn direct() { assert_eq!(2, std::hint::black_box(2)); }
#[test] fn picks() { assert_eq!(unsafe { pick() }, 5); }
";
	let edited = source.replace("black_box(2)", "black_box(unsafe { extra })");
	let root = |text: &str| {
		let test = workshop.tests(text, &[]);
		reach(&[&test, &list, &part, &weak, &strong]).root
	};

	assert_ne!(root(source), root(&edited));
}
