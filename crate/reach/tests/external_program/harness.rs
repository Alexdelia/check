use std::sync::Arc;

use object::AtomTable;
use reach::ProgramReach;

use crate::compiled::{Workshop, changed, reach, set};

const SOURCE: &str = "
#[inline(never)] fn width(n: u32) -> u32 { std::hint::black_box(n) + 1 }
#[test] fn widens() { assert_eq!(width(2), 3); }
#[test] fn stands_alone() { assert_eq!(std::hint::black_box(1), 1); }
";

fn edit_chooses_its_test(option_list: &[&str]) {
	let workshop = Workshop::new();
	let before = reach(&[&workshop.tests(SOURCE, option_list)]);
	let edited = SOURCE.replace("+ 1 }", "+ 2 }");
	let after = reach(&[&workshop.tests(&edited, option_list)]);

	assert_eq!(before.test_map.len(), 2, "{option_list:?}");
	assert_eq!(changed(&before, &after), set(&["widens"]));
}

fn program(source: &str, option_list: &[&str]) -> ProgramReach {
	let workshop = Workshop::new();
	workshop.write("test.rs", source);
	let fixed = ["--edition=2024", "--emit=obj", "test.rs"];
	workshop.run("rustc", &[&fixed, option_list].concat());
	let table: Arc<AtomTable> = workshop.object("test.o");
	reach(&[&table])
}

#[test]
fn tests_of_a_crate_called_test_are_found() {
	for mangling in ["v0", "legacy"] {
		let option = format!("-Csymbol-mangling-version={mangling}");
		edit_chooses_its_test(&["--crate-name=test", &option, "-Zunstable-options"]);
	}
}

#[test]
fn function_with_the_name_of_the_harness_counts_for_main() {
	let source = "
fn test_main() { println!(\"1\") }
fn main() { std::thread::spawn(test_main).join().unwrap(); }
";
	for mangling in ["v0", "legacy"] {
		let option = format!("-Csymbol-mangling-version={mangling}");
		let main = |text: &str| program(text, &[&option, "-Zunstable-options"]).main;

		assert_ne!(main(source), main(&source.replace("\"1\"", "\"2\"")));
	}
}

#[test]
fn library_with_the_name_of_the_harness_counts_for_main() {
	let library = "#[inline(never)] pub fn test_main() -> u32 { std::hint::black_box(1) }";
	let main = |text: &str| {
		let workshop = Workshop::new();
		let table = workshop.library("test", text, &[]);
		workshop.write("case.rs", "fn main() { test::test_main(); }");
		let fixed = ["--edition=2024", "--emit=obj", "--extern=test=libtest.rlib"];
		workshop.run("rustc", &[&fixed[..], &["case.rs"]].concat());
		reach(&[&workshop.object("case.o"), &table]).main
	};

	assert_ne!(main(library), main(&library.replace("(1)", "(2)")));
}
