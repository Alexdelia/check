use std::fs;
use std::sync::Arc;

use object::{AtomTable, archive_table};
use reach::{EarlierProgram, Link, LinkInput, ProgramReach, ReachGraph};

use crate::compiled::{Workshop, changed, exists, reach, set};
use crate::program::program_on_path;

const USER: &str = "
#[inline(never)] pub fn current() -> u32 { old::value() }
#[test] fn current_is_one() { assert_eq!(current(), 1); }
#[test] fn new_is_two() { assert_eq!(new::value(), 2); }
#[test] fn old_is_one() { assert_eq!(old::value(), 1); }
";

struct Twin {
	table_list: [Arc<AtomTable>; 2],
	workshop: Workshop,
}

impl Twin {
	fn new() -> Self {
		let workshop = Workshop::new();
		let table_list = [("one", "1"), ("two", "2")].map(|(version, value)| {
			let source = format!(
				"#[inline(never)] pub fn value() -> u32 {{ std::hint::black_box({value}) }}"
			);
			let extra = format!("-Cextra-filename=-{version}");
			let metadata = format!("-Cmetadata={version}");
			workshop.write("dep.rs", &source);
			workshop.run("rustc", &["--crate-type=rlib", "dep.rs", &extra, &metadata]);
			let file = workshop.path(&format!("libdep-{version}.rlib"));
			Arc::new(archive_table(&fs::read(file).unwrap()).unwrap())
		});
		Self {
			table_list,
			workshop,
		}
	}

	fn reach(&self, source: &str) -> ProgramReach {
		let user = self.workshop.tests(
			source,
			&[
				"--extern=old=libdep-one.rlib",
				"--extern=new=libdep-two.rlib",
			],
		);
		let [one, two] = &self.table_list;
		reach(&[&user, one, two])
	}
}

#[test]
fn call_moved_to_the_other_version_of_a_crate_chooses_its_tests() {
	let twin = Twin::new();
	let before = twin.reach(USER);
	let after = twin.reach(&USER.replacen("old::value()", "new::value()", 1));

	assert_eq!(changed(&before, &after), set(&["current_is_one"]));
}

#[test]
fn cause_names_the_nearest_changed_function() {
	let workshop = Workshop::new();
	let source = "
#[inline(never)] fn far() -> u32 { std::hint::black_box(1) }
#[inline(never)] fn near() -> u32 { far() }
#[test] fn calls() { assert_eq!(near(), 1); }
#[test] fn stands_alone() {}
";
	let before_list = [workshop.tests(source, &[])];
	let after_list = [workshop.tests(&source.replace("black_box(1)", "black_box(2)"), &[])];
	let link = Link::default();
	let before = ReachGraph::new(&link, &before_list).unwrap();
	let earlier = EarlierProgram {
		mark_list: before.mark_list(),
		whole: before.program_reach(None).unwrap().whole,
	};
	let after = ReachGraph::new(&link, &after_list).unwrap();
	let mut found = after.program_reach(None).unwrap();
	after.explain(&mut found, &earlier);

	assert_eq!(found.earlier, Some(earlier.whole));
	assert_eq!(found.test_map["calls"].cause.as_deref(), Some("case::far"));
	assert_eq!(found.test_map["stands_alone"].cause, None);
}

#[test]
fn inputs_of_a_real_link_are_found() {
	let workshop = Workshop::new();
	workshop.write("case.rs", "#[test] fn passes() {}");
	workshop.write(
		"linker",
		&format!(
			"#!{shell}\nprintf '%s\\n' \"$@\" > {argument}\nexec cc \"$@\"\n",
			shell = program_on_path("bash").display(),
			argument = workshop.path("argument").display(),
		),
	);
	workshop.run("chmod", &["+x", "linker"]);
	let linker = format!("-Clinker={}", workshop.path("linker").display());
	workshop.run("rustc", &["--test", "case.rs", "-Csave-temps", &linker]);
	let argument_list: Vec<_> = fs::read_to_string(workshop.path("argument"))
		.unwrap()
		.lines()
		.map(Into::into)
		.collect();
	let link = Link::new(&argument_list, &exists);

	let is_any = |matches: fn(&LinkInput) -> bool| link.input_list.iter().any(matches);
	assert!(is_any(|input| matches!(input, LinkInput::Object(_))));
	assert!(is_any(|input| matches!(input, LinkInput::Toolchain(_))));
	assert!(!is_any(|input| matches!(input, LinkInput::Archive(_))));
	assert!(link.output.is_some());
}
