use std::fs;
use std::sync::Arc;

use object::{AtomTable, archive_table};
use reach::{Link, LinkInput, ProgramReach};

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
