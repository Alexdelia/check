use std::sync::Arc;

use reach::Undecided;

use crate::compiled::{Built, Workshop};
use crate::linked_file::Linker;

const BLANK_MAIN: &str = "int main(void) { return 0; }";
const MAIN: &str = "int value(void); int counted(void) { return 7; }
	int main(void) { return value() + counted(); }";

fn constructor(workshop: &Workshop, value: u32) -> Built {
	let source = format!(
		"extern void put(const int *); static const int own[2] = {{{value}, 3}};
		__attribute__((constructor)) static void run(void) {{ put(own); }}"
	);
	workshop.compiled_c("same", &source)
}

fn jumping(workshop: &Workshop, file: &str, to: &str) -> Built {
	let source = format!(
		"static __attribute__((used)) int plain(void) {{ return 1; }}
		__asm__(\".globl value\\n.type value,@function\\nvalue: jmp {to}\\n.size value, .-value\");"
	);
	workshop.compiled_c(file, &source)
}

#[test]
fn constructors_of_one_file_name_are_told_apart_by_their_own_data() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", BLANK_MAIN);
	let one = constructor(&workshop, 1);
	let two = constructor(&workshop, 2);

	for linker in Linker::ALL {
		let root = |list: [&Built; 2]| linker.link(&[&main, list[0], list[1]], &[]).root();

		assert_ne!(root([&one, &two]), root([&two, &one]), "{linker:?}");
	}
}

#[test]
fn function_that_differs_only_in_whom_it_jumps_to_is_not_ours() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let ours = jumping(&workshop, "ours", "counted");
	let theirs = jumping(&workshop, "theirs", "plain");

	for linker in Linker::ALL {
		let root = |held: &Built| {
			let mut linked = linker.link(&[&main, held], &[]);
			linked.table_list = [&main, &ours]
				.iter()
				.map(|built| Arc::clone(&built.table))
				.collect();
			linked.root()
		};

		assert_ne!(root(&ours), root(&theirs), "{linker:?}");
	}
}

#[test]
fn function_that_calls_an_indirect_one_is_told_from_its_copy() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let indirect = "static int pick(void) { return 1; }
		static void *choose(void) { return pick; }
		static int inner(void) __attribute__((ifunc(\"choose\")));
		__attribute__((weak)) int value(void) { return inner() + 1; }";
	let plain = "int counted(void);
		__attribute__((weak)) int value(void) { return counted() + 1; }";

	for linker in Linker::ALL {
		let first = workshop.compiled_c("first", indirect);
		let second = workshop.compiled_c("second", plain);
		let told = |list: [&Built; 2]| {
			linker
				.link(&[&main, list[0], list[1]], &["-static"])
				.decided(None)
				.map(|found| found.main)
		};
		let undecided = Err(Undecided::Ambiguous("value".to_owned()));

		assert_eq!(told([&first, &second]), undecided, "{linker:?}");
	}
}

#[test]
fn copy_that_points_to_nothing_of_its_own_does_not_win_over_one_that_points_elsewhere() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c(
		"main",
		"int *value(void); int main(void) { return *value(); }",
	);
	let part = |file: &str, data: &str| {
		let source =
			format!("{data}; __attribute__((weak)) int *value(void) {{ return own + 1; }}");
		workshop.compiled_c(file, &source)
	};
	let aimed = part("aimed", "static int own[3] = {1, 2, 3}");
	let blank = part("blank", "static int own[3]");

	for linker in Linker::ALL {
		let told = |list: [&Built; 2]| {
			linker
				.link(&[&main, list[0], list[1]], &[])
				.decided(None)
				.map(drop)
		};

		assert_eq!(told([&aimed, &blank]), Ok(()), "{linker:?}");
		assert_eq!(
			told([&blank, &aimed]),
			Err(Undecided::Ambiguous("value".to_owned())),
			"{linker:?}"
		);
	}
}

#[test]
fn function_that_asks_for_a_name_nobody_defines_is_still_ours() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c(
		"main",
		"int value(void); int main(void) { return value(); }",
	);
	let source = "extern int absent(void) __attribute__((weak));
		int value(void) { return absent ? absent() : 3; }";

	for (option, flag) in [
		("-fno-pie", "-no-pie"),
		("-fPIE", "-pie"),
		("-fPIC", "-pie"),
	] {
		let ours = workshop.compiled_c_with("ours", source, &[option]);
		for linker in Linker::ALL {
			let told = linker
				.link(&[&main, &ours], &[flag])
				.decided(None)
				.map(drop);

			assert_eq!(told, Ok(()), "{linker:?} {flag} {option}");
		}
	}
}
