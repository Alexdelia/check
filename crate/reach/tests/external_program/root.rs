use crate::compiled::{Workshop, reach};

const TEST: &str = "#[test] fn passes() {}";

fn root_changes(source: &str, from: &str, to: &str) {
	let workshop = Workshop::new();
	let test = workshop.tests(TEST, &[]);
	let before = workshop.compiled_c("part", source);
	let after = workshop.compiled_c("part", &source.replacen(from, to, 1));

	assert!(source.contains(from));
	assert_ne!(
		reach(&[&test, &before]).root,
		reach(&[&test, &after]).root,
		"{from} -> {to}"
	);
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
fn strength_of_a_symbol_counts() {
	root_changes(
		"__attribute__((weak)) int shared(void) { return 1; }",
		"__attribute__((weak))",
		"",
	);
}

#[test]
fn order_of_constructors_counts() {
	let workshop = Workshop::new();
	let test = workshop.tests(TEST, &[]);
	let part = |name: &str, value: &str| {
		workshop.compiled_c(
			name,
			&format!(
				"extern volatile int seen;
				__attribute__((constructor)) static void run(void) {{ seen = {value}; }}"
			),
		)
	};
	let one = part("one", "1");
	let two = part("two", "2");

	assert_ne!(
		reach(&[&test, &one, &two]).root,
		reach(&[&test, &two, &one]).root
	);
}

#[test]
fn assembler_block_is_one_atom() {
	let workshop = Workshop::new();
	let source = |value: &str| {
		format!(
			"#![allow(dead_code)]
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
	let test = workshop.tests(TEST, &[]);
	let root = |first: &str, second: &str| {
		let part = workshop.assembled("part", &source(first, second));
		reach(&[&test, &part]).root
	};

	assert_eq!(root("a", "text"), root("longer", "text"));
	assert_ne!(root("a", "text"), root("a", "test"));
}
