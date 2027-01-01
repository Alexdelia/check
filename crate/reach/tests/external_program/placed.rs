use crate::compiled::{Workshop, reach};
use crate::linked_file::Linker;

const STATIC_PROGRAM: [&str; 1] = ["-no-pie"];

#[test]
fn every_section_of_a_listed_name_counts() {
	let workshop = Workshop::new();
	let list = "extern const int __start_set[], __stop_set[];
		static __attribute__((section(\"set,\\\"aw\\\",@nobits#\"), used)) int empty;
		int main(void) { return __stop_set - __start_set; }";
	let main = workshop.compiled_c("main", list);

	for linker in Linker::ALL {
		let root = |value: u32| {
			let source =
				format!("static __attribute__((section(\"set\"), used)) int element = {value};");
			let element = workshop.compiled_c("element", &source);
			linker.link(&[&element, &main], &[]).root()
		};

		assert_ne!(root(1), root(2), "{linker:?}");
	}
}

#[test]
fn function_with_a_version_counts() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c(
		"main",
		"int value(void); int main(void) { return value(); }",
	);
	for version in ["value@@@V1", "value@@V1"] {
		let program = |value: u32| {
			let source = format!(
				".globl inner\n.type inner,@function\ninner: mov ${value}, %eax\n ret
				.size inner, .-inner\n.symver inner, {version}\n"
			);
			reach(&[&main, &workshop.assembled("part", &source)])
		};

		assert_ne!(program(1).root, program(2).root, "{version}");
		assert_ne!(program(1).main, program(2).main, "{version}");
	}
}

#[test]
fn value_of_an_absolute_name_counts() {
	let workshop = Workshop::new();
	let main = workshop.compiled_c("main", "int main(void) { return 0; }");

	for linker in Linker::ALL {
		let root = |value: u32| {
			let part = workshop.assembled("part", &format!(".globl level\n.set level, {value}\n"));
			linker.link(&[&main, &part], &[]).root()
		};

		assert_ne!(root(5), root(6), "{linker:?}");
	}
}

#[test]
fn variable_of_a_shared_library_that_moves_into_the_program_changes_the_root() {
	let workshop = Workshop::new();
	let library = workshop.shared_library(
		"state",
		"int state, more; int own(void) { return 1; } int bump(void) { return ++state; }",
		&[],
	);
	let source =
		"extern int state, more; int bump(void); int own(void); int seen(void) { return 1; }
		typedef int (*call)(void);
		int main(void) { call volatile to = seen; return bump() + to(); }";

	for linker in Linker::ALL {
		let root = |edited: &str| {
			let main = workshop.compiled_c("main", edited);
			let option_list = [&STATIC_PROGRAM[..], &[library.as_str()]].concat();
			linker
				.link(&[&main], &option_list)
				.known_by(&[&library])
				.root()
		};
		let reading = |name: &str| root(&source.replace("+ to()", &format!("+ {name}")));

		for (from, to) in [("+ to()", "+ state"), ("= seen", "= own")] {
			assert_ne!(
				root(source),
				root(&source.replace(from, to)),
				"{linker:?} {to}"
			);
		}
		assert_ne!(reading("state"), reading("more"), "{linker:?}");
	}
}
