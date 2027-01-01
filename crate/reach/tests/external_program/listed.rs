use crate::compiled::Workshop;
use crate::linked_file::Linker;

const DROP_UNUSED: [&str; 3] = ["--gc-sections", "-z", "start-stop-gc"];
const LIST: &str = "
extern int __start_items[], __stop_items[];
__attribute__((section(\"items\"), used, retain)) int always = 1;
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

fn root_changes(linker: Linker, attribute: &str) -> bool {
	let workshop = Workshop::new();
	let list = workshop.compiled_c("list", LIST);
	let item = format!("__attribute__((section(\"items\"), {attribute})) int extra = 2;");
	let part = workshop.compiled_c("part", &item);
	let edited = TEST.replace("black_box(2)", "black_box(unsafe { extra })");
	let unused = workshop.archive("unused", &[("unused", UNUSED)]);
	let root = |source: &str| {
		let test = workshop.tests(source, &[]);
		linker
			.link(&[&test, &list, &part, &unused], &DROP_UNUSED)
			.root()
	};

	root(TEST) != root(&edited)
}

#[test]
fn row_the_linker_may_drop_counts_with_who_refers_to_it() {
	for linker in Linker::ALL {
		assert!(root_changes(linker, "used"), "{linker:?}");
		assert!(!root_changes(linker, "used, retain"), "{linker:?}");
	}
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
		Linker::Gnu
			.link(&[&test, &list, &part, &weak, &strong], &DROP_UNUSED)
			.root()
	};

	assert_ne!(root(source), root(&edited));
}
