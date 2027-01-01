use std::sync::Arc;

use reach::Undecided;

use crate::compiled::{Built, Workshop};
use crate::linked_file::Linker;

const MAIN: &str = "int main(void) { return 0; }";
const THREAD_OPTION_LIST: [&[&str]; 5] = [
	&["-ftls-model=global-dynamic", "-mtls-dialect=gnu"],
	&["-ftls-model=global-dynamic", "-mtls-dialect=gnu2"],
	&["-ftls-model=local-dynamic", "-mtls-dialect=gnu"],
	&["-ftls-model=initial-exec"],
	&["-ftls-model=local-exec"],
];

fn constructor(workshop: &Workshop, file: &str, name: &str, value: u32) -> Built {
	let source = format!(
		"extern volatile int seen;
		__attribute__((constructor)) static void {name}(void) {{ seen = {value}; }}"
	);
	workshop.compiled_c(file, &source)
}

#[test]
fn constructors_of_one_name_are_told_apart_by_their_file() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let part = |file: &str, value: u32| {
		let source = format!(
			"extern void put(const int *); static const int own[2] = {{{value}, 3}};
			__attribute__((constructor)) static void run(void) {{ put(own); }}"
		);
		workshop.compiled_c(file, &source)
	};
	let one = part("one", 1);
	let two = part("two", 2);

	for linker in Linker::ALL {
		let root = |list: [&Built; 2]| linker.link(&[&main, list[0], list[1]], &[]).root();

		assert_ne!(root([&one, &two]), root([&two, &one]), "{linker:?}");
	}
}

#[test]
fn constructor_with_other_bytes_than_ours_is_undecided() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let mut ours = constructor(&workshop, "ours", "run", 1);
	ours.content = constructor(&workshop, "ours", "run", 2).content;

	assert_eq!(
		Linker::Gnu.link(&[&main, &ours], &[]).decided(None),
		Err(Undecided::Ambiguous("run".to_owned()))
	);
}

#[test]
fn constructor_of_the_toolchain_counts_by_name() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let root = |name: &str, value: u32| {
		let mut theirs = constructor(&workshop, "theirs", name, value);
		theirs.table = Arc::default();
		Linker::Gnu.link(&[&main, &theirs], &[]).root()
	};

	assert_eq!(root("one", 1), root("one", 2));
	assert_ne!(root("one", 1), root("two", 1));
}

#[test]
fn listed_element_without_a_name_is_undecided() {
	let workshop = Workshop::new();
	let list = "extern int __start_items[], __stop_items[];
		int main(void) { return __stop_items - __start_items; }";
	let main = workshop.compiled_c("main", list);
	let element = |label: &str| {
		let source = format!(".section items,\"aw\",@progbits\n.globl one\n{label}: .long 5\n");
		workshop.assembled("element", &source)
	};
	let decided = |label: &str| {
		Linker::Gnu
			.link(&[&main, &element(label)], &[])
			.decided(None)
			.map(drop)
	};

	assert_eq!(decided("one"), Ok(()));
	assert_eq!(
		decided(".Lhidden"),
		Err(Undecided::Ambiguous("items".to_owned()))
	);
}

#[test]
fn thread_variable_is_told_through_every_way_to_reach_it() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c(
		"main",
		"__thread int shared = 3; int main(void) { return 0; }",
	);
	for option_list in THREAD_OPTION_LIST {
		let part = |file: &str, value: u32| {
			let source = format!(
				"extern __thread int shared;
				static __thread volatile int own;
				__attribute__((constructor)) static void run(void) {{ own = {value}; shared = {value}; }}"
			);
			workshop.compiled_c_with(file, &source, &[&["-fPIC"], option_list].concat())
		};
		let one = part("one", 1);
		let two = part("two", 2);
		for linker in Linker::ALL {
			let root = |list: [&Built; 2]| linker.link(&[&main, list[0], list[1]], &[]).root();

			assert_ne!(
				root([&one, &two]),
				root([&two, &one]),
				"{linker:?} {option_list:?}"
			);
		}
	}
}

#[test]
fn thread_variable_that_the_program_holds_is_the_one_that_counts() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let filler = workshop.compiled_c("filler", "__thread int filler[4] = {9, 9, 9, 9};");
	let weak = workshop.compiled_c("weak", "__attribute__((weak)) __thread int level = 3;");
	let strong = workshop.compiled_c("strong", "__thread int level = 4;");
	for linker in Linker::ALL {
		linker
			.link(&[&main, &filler, &weak, &strong], &[])
			.decided(None)
			.map(drop)
			.unwrap();
	}
}

#[test]
fn program_without_names_is_undecided_only_when_they_matter() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let constructor = constructor(&workshop, "ours", "run", 1);
	let named = workshop.compiled_c("named", "int extra(void) { return 1; }");
	let weak = workshop.compiled_c(
		"weak",
		"extern int hook(void) __attribute__((weak)); static int *volatile seen;
		static int (*volatile found)(void); int main(void) { found = hook; return seen == 0; }",
	);
	let decided = |list: &[&Built]| Linker::Gnu.link(list, &["-s"]).decided(None).map(drop);

	assert_eq!(decided(&[&main]), Ok(()));
	for list in [&[&main, &constructor][..], &[&main, &named], &[&weak]] {
		assert_eq!(decided(list), Err(Undecided::NoNameTable));
	}
}
