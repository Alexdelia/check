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

#[test]
fn copies_that_only_what_they_point_to_tells_apart_are_decided() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c(
		"main",
		"const int *shared(void); int main(void) { return *shared(); }",
	);
	for option in ["-fno-pic", "-fPIC"] {
		let part = |file: &str, value: u32| {
			let source = format!(
				"static const int own[3] = {{{value}, 3, 4}};
				__attribute__((weak)) const int *shared(void) {{ return own + 1; }}"
			);
			workshop.compiled_c_with(file, &source, &[option])
		};
		let one = part("one", 1);
		let two = part("two", 2);
		for linker in Linker::ALL {
			let main_reach = |list: &[&Built]| {
				linker
					.link(&[&[&main], list].concat(), &[])
					.decided(None)
					.map(|found| found.main)
			};
			let alone = main_reach(&[&one]);

			assert!(alone.is_ok(), "{linker:?} {option}");
			assert_eq!(main_reach(&[&one, &two]), alone, "{linker:?} {option}");
			assert_ne!(main_reach(&[&two, &one]), alone, "{linker:?} {option}");
		}
	}
}

#[test]
fn copies_of_1_archive_are_told_apart_by_their_own_data() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c(
		"main",
		"int first(int); const int *shared(void); int main(void) { return first(1) + *shared(); }",
	);
	for (linker, option) in [(Linker::Gnu, "-fno-pic"), (Linker::Lld, "-fPIC")] {
		let part = |file: &str, value: u32, function: &str| {
			let source = format!("static const int own[3] = {{{value}, 3, 4}}; {function}");
			workshop.compiled_c_with(file, &source, &[option])
		};
		let first = part("first", 1, "int first(int at) { return own[at]; }");
		let shared = "__attribute__((weak)) const int *shared(void) { return own + 1; }";
		let one = part(
			"one",
			1,
			&format!("int before(void) {{ return 0; }} {shared}"),
		);
		let two = part("two", 2, shared);
		let main_reach = |list: &[&Built]| {
			linker
				.link(&[&[&main], list].concat(), &[])
				.decided(None)
				.map(|found| found.main)
		};
		for (held, other) in [(&one, &two), (&two, &one)] {
			let archive = workshop.archive_of("part", &[&first, held, other]);
			let apart = main_reach(&[&first, held]);

			assert!(apart.is_ok(), "{linker:?} {option}");
			assert_eq!(main_reach(&[&archive]), apart, "{linker:?} {option}");
		}
	}
}

#[test]
fn variable_without_bytes_is_told_from_one_with_a_value() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", "extern int level; int main(void) { return level; }");
	for (weak, strong) in [
		("int level;", "int level = 3;"),
		("int level = 3;", "int level;"),
		(
			"__thread int other; __thread int level;",
			"__thread int level = 3;",
		),
		(
			"__thread int level = 3;",
			"__thread int other; __thread int level;",
		),
	] {
		let source = weak.replace("int level", "int level __attribute__((weak))");
		let weak_part = workshop.compiled_c("weak", &source);
		let strong_part = workshop.compiled_c("strong", strong);
		let user = if weak.contains("__thread") {
			workshop.compiled_c("main", "int main(void) { return 0; }")
		} else {
			main.clone()
		};
		for linker in Linker::ALL {
			assert_eq!(
				linker
					.link(&[&user, &weak_part, &strong_part], &[])
					.decided(None)
					.map(drop),
				Ok(()),
				"{linker:?} {weak} {strong}"
			);
		}
	}
}

#[test]
fn program_of_another_crate_is_told() {
	let workshop = Workshop::new();
	let source = "#[test] fn passes() {}";
	let ours = workshop.tests(source, &["-Cmetadata=ours"]);
	let theirs = workshop.tests(source, &["-Cmetadata=theirs"]);
	let mut linked = Linker::Gnu.link(&[&ours], &[]);

	assert_eq!(linked.decided(None).map(drop), Ok(()));
	linked.table_list = vec![Arc::clone(&theirs.table)];
	assert_eq!(linked.decided(None), Err(Undecided::OtherProgram));
}

#[test]
fn common_variable_is_told_from_one_with_a_value() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", "extern int level; int main(void) { return level; }");
	let common = workshop.compiled_c_with("common", "int level;", &["-fcommon"]);
	let filled = workshop.compiled_c("filled", "int level = 3;");
	for linker in Linker::ALL {
		for list in [[&common, &filled], [&filled, &common]] {
			assert_eq!(
				linker
					.link(&[&main, list[0], list[1]], &[])
					.decided(None)
					.map(drop),
				Ok(()),
				"{linker:?}"
			);
		}
	}
}
