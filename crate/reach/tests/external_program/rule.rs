use object::Sample;
use reach::{Link, line_place, program_reach};

use crate::compiled::{Workshop, reach};

const USER: &str = ".text
.globl main
main: lea target(%rip), %rax
 ret
";

fn main_differs(before: &str, after: &str) -> bool {
	let workshop = Workshop::new();
	let main = |source: &str| reach(&[&workshop.assembled("part", source)]).main;
	main(&format!("{USER}{before}")) != main(&format!("{USER}{after}"))
}

fn root_differs(before: &str, after: &str) -> bool {
	let workshop = Workshop::new();
	let root = |source: &str| reach(&[&workshop.assembled("part", source)]).root;
	root(&format!("{USER}{before}")) != root(&format!("{USER}{after}"))
}

#[test]
fn copy_of_a_shared_definition_in_another_file_counts() {
	for section in [
		".section .text.target,\"axG\",@progbits,target,comdat\n.globl target",
		".section .text.target,\"ax\",@progbits\n.weak target",
	] {
		let workshop = Workshop::new();
		let copy = |value: u32| format!("{section}\ntarget: mov ${value}, %eax\n ret\n");
		let user = workshop.assembled("user", &format!("{USER}{first}", first = copy(1)));
		let main =
			|name: &str, value: u32| reach(&[&user, &workshop.assembled(name, &copy(value))]).main;

		assert_ne!(main("one", 2), main("two", 3), "{section}");
	}
}

#[test]
fn place_of_a_name_in_its_section_counts() {
	let body = |first: &str, second: &str| {
		format!(
			".section .text.part,\"ax\",@progbits
			.globl first
			first: nop
			{first}
			nop
			{second}
			ret"
		)
	};
	let label = ".globl target\ntarget:";
	let workshop = Workshop::new();
	let user = workshop.assembled("user", USER);
	let main = |source: &str| reach(&[&user, &workshop.assembled("part", source)]).main;

	assert_ne!(main(&body(label, "")), main(&body("", label)));
}

#[test]
fn function_that_picks_its_code_at_the_start_is_told_apart() {
	let body = |kind: &str, binding: &str| {
		format!(
			".section .text.target,\"ax\",@progbits
			.type target, {kind}
			{binding} target
			target: ret
			"
		)
	};
	let indirect = "@gnu_indirect_function";

	for binding in [".globl", ".local"] {
		assert!(main_differs(
			&body("@function", binding),
			&body(indirect, binding)
		));
	}
	let workshop = Workshop::new();
	let user = workshop.assembled("user", USER);
	let main = |kind: &str| {
		let part = workshop.assembled("part", &body(kind, ".globl"));
		reach(&[&user, &part]).main
	};
	assert_ne!(main("@function"), main(indirect));
}

#[test]
fn every_kind_of_start_section_counts() {
	for section in [
		".init,\"ax\",@progbits",
		".fini,\"ax\",@progbits",
		".ctors.1,\"aw\",@progbits",
		".dtors,\"aw\",@progbits",
		".odd,\"aw\",@init_array",
		".odd,\"aw\",@fini_array",
		".odd,\"aw\",@preinit_array",
		".preinit_array,\"aw\",@progbits",
	] {
		let part = |value: u32| format!("target: ret\n.section {section}\n.quad {value}\n");
		assert!(root_differs(&part(1), &part(2)), "{section}");
	}
	let plain =
		|value: u32| format!("target: ret\n.section .odd,\"aw\",@progbits\n.quad {value}\n");
	assert!(!root_differs(&plain(1), &plain(2)));
}

#[test]
fn equal_variables_of_two_files_are_two_variables() {
	let workshop = Workshop::new();
	let part = |name: &str| {
		let source = format!(
			".text\n.globl {name}\n{name}: incl seen(%rip)\n ret\n.local seen\n.comm seen,4,4\n"
		);
		workshop.assembled(name, &source)
	};
	let one = part("one");
	let two = part("two");
	let main = |target: &str| {
		let user = workshop.assembled("user", &USER.replace("target", target));
		reach(&[&user, &one, &two]).main
	};

	assert_ne!(main("one"), main("two"));
}

#[test]
fn alignment_of_a_common_variable_counts() {
	assert!(main_differs(".comm target,4,4\n", ".comm target,4,64\n"));
}

#[test]
fn line_of_a_test_does_not_count_once_its_place_is_known() {
	let workshop = Workshop::new();
	let source = "#[test] fn empty() {}\n";
	let table_list = [workshop.tests(source, &[])];
	let place = |sample: &Sample| line_place(sample, &[1, 12, 1, 17]);
	let line = table_list[0].sample_list.iter().find_map(place);
	assert!(
		line.is_some(),
		"{samples:?}",
		samples = table_list[0].sample_list
	);
	let moved = [workshop.tests(&format!("\n\n{source}"), &[])];
	let reach = |link: &Link, tables| program_reach(link, tables, None).unwrap().test_map;
	let unknown = Link::default();
	let known = Link {
		descriptor_line: line,
		..Link::default()
	};

	assert_eq!(reach(&known, &table_list), reach(&known, &moved));
	assert_ne!(reach(&unknown, &table_list), reach(&unknown, &moved));
}
