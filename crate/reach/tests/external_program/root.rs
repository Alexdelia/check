use std::sync::Arc;

use reach::Undecided;

use crate::compiled::{Built, Workshop, reach};
use crate::linked_file::Linker;

const MAIN: &str = "int main(void) { return 0; }";

fn root_changes(source: &str, from: &str, to: &str) {
	assert!(source.contains(from));
	assert!(
		is_root_changed(source, &source.replacen(from, to, 1)),
		"{from} -> {to}"
	);
}

fn is_root_changed(before: &str, after: &str) -> bool {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let root = |source: &str| reach(&[&main, &workshop.compiled_c("part", source)]).root;
	root(before) != root(after)
}

fn constructor(workshop: &Workshop, file: &str, name: &str, value: &str) -> Built {
	let source = format!(
		"extern volatile int seen;
		__attribute__((constructor)) static void {name}(void) {{ seen = {value}; }}"
	);
	workshop.compiled_c(file, &source)
}

#[test]
fn static_function_of_c_counts_for_its_caller() {
	root_changes(
		"static __attribute__((noinline)) int inner(int a) { return a * 3; }
		int outer(int a) { return inner(a) + inner(a + 1); }",
		"a * 3",
		"a * 5",
	);
}

#[test]
fn constructor_counts() {
	root_changes(
		"static volatile int seen;
		__attribute__((constructor)) static void first(void) { seen = 1; }",
		"seen = 1",
		"seen = 2",
	);
}

#[test]
fn row_of_a_registered_section_counts() {
	root_changes(
		"extern int __start_row[], __stop_row[];
		static __attribute__((section(\"row\"), used)) int one = 4;
		int count(void) { return __stop_row - __start_row; }",
		"= 4",
		"= 5",
	);
}

#[test]
fn strength_of_the_only_definition_does_not_count() {
	let source = "__attribute__((weak)) int shared(void) { return 1; }";

	assert!(!is_root_changed(
		source,
		&source.replace("__attribute__((weak))", "")
	));
}

#[test]
fn order_of_constructors_counts() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let one = constructor(&workshop, "one", "run", "1");
	let two = constructor(&workshop, "two", "run", "2");

	for linker in Linker::ALL {
		for option_list in [
			&[][..],
			&["-pie"],
			&["-pie", "-z", "pack-relative-relocs"],
			&["-x"],
		] {
			let root =
				|list: [&Built; 2]| linker.link(&[&main, list[0], list[1]], option_list).root();

			assert_eq!(root([&one, &two]), root([&one, &two]));
			assert_ne!(
				root([&one, &two]),
				root([&two, &one]),
				"{linker:?} {option_list:?}"
			);
		}
	}
}

#[test]
fn constructors_that_only_their_place_tells_apart_are_undecided() {
	let workshop = Workshop::new();
	let part = |value: u32| {
		let source = format!(
			"extern void put(const int *); static const int own[2] = {{{value}, 3}};
			__attribute__((constructor)) static void run(void) {{ put(own); }}"
		);
		workshop.compiled_c("same", &source)
	};
	let main = workshop.compiled_c("main", MAIN);
	let linked = |list: [&Built; 2]| {
		Linker::Gnu
			.link(&[&main, list[0], list[1]], &[])
			.decided(None)
			.map(|found| found.root)
	};
	let one = part(1);

	assert_eq!(
		linked([&one, &part(2)]),
		Err(Undecided::Ambiguous("run".to_owned()))
	);
	assert_eq!(linked([&one, &part(1)]), linked([&part(1), &one]));
}

#[test]
fn constructor_without_a_name_is_told_by_its_bytes() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let part = |name: &str, value: u32| {
		let source = format!(
			".section .text.run,\"ax\",@progbits\n.Lrun: mov ${value}, %eax\n ret
			.section .init_array,\"aw\",@init_array\n.quad .Lrun\n"
		);
		workshop.assembled(name, &source)
	};
	let one = part("one", 1);
	let two = part("two", 2);

	assert_ne!(
		reach(&[&main, &one, &two]).root,
		reach(&[&main, &two, &one]).root
	);
}

#[test]
fn assembler_block_is_one_atom() {
	let workshop = Workshop::new();
	let source = |value: &str| {
		format!(
			"#![warn(dead_code)]
			std::arch::global_asm!(\".globl outer\", \"outer:\", \"call inner\", \"ret\", \"inner:\", \"mov eax, {value}\", \"ret\");
			unsafe extern \"C\" {{ fn outer() -> u32; }}
			#[test] fn calls() {{ assert_eq!(unsafe {{ outer() }}, 1); }}"
		)
	};
	let before = reach(&[&workshop.tests(&source("1"), &[])]);
	let after = reach(&[&workshop.tests(&source("2"), &[])]);

	assert_ne!(before.root, after.root);
	assert_ne!(
		before.test_map["calls"].reach,
		after.test_map["calls"].reach
	);
}

#[test]
fn string_in_a_merged_section_is_told_by_its_text() {
	let workshop = Workshop::new();
	let source = |first: &str, second: &str| {
		format!(
			".section .rodata.str,\"aMS\",@progbits,1
			one: .asciz \"{first}\"
			two: .asciz \"{second}\"
			.text
			.globl read
			read: lea two(%rip), %rax
			ret"
		)
	};
	let main = workshop.compiled_c("main", MAIN);
	let root = |first: &str, second: &str| {
		let part = workshop.assembled("part", &source(first, second));
		reach(&[&main, &part]).root
	};

	assert_eq!(root("a", "text"), root("longer", "text"));
	assert_ne!(root("a", "text"), root("a", "test"));
}

#[test]
fn constructor_of_the_toolchain_without_a_name_is_undecided() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", MAIN);
	let ours = constructor(&workshop, "ours", "run", "1");
	let mut theirs = constructor(&workshop, "theirs", "other", "2");
	theirs.table = Arc::default();
	let linked = Linker::Gnu.link(&[&main, &ours, &theirs], &["-x"]);

	assert_eq!(linked.decided(None), Err(Undecided::NoNameTable));
}
