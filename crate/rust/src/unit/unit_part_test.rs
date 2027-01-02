use std::fs::Metadata;
use std::path::Path;

use trace::{Access, Part, Place, Role, Trace, Unseen};

use crate::is_compile;
use crate::test_support::unit_folder::{NEW, OLD, UnitProject};
use crate::unit::unit_listing::unit_listing;
use crate::unit::unit_part::process_list;

fn part(process: u32, line: &str) -> Part {
	Part {
		argument_list: line.split(' ').map(Into::into).collect(),
		process,
		..Part::default()
	}
}

#[test]
fn every_process_finds_its_unit() {
	for layout in [NEW, OLD] {
		let project = UnitProject::new(layout);
		project.compiled("one", "1111111111111111", &[]);
		project.compiled("other", "3333333333333333", &[]);
		project.script_run("two", "2222222222222222", "");
		let target = project.target().display().to_string();
		let part_list = [
			part(1, "rustup-shim rustc"),
			part(
				1,
				&format!(
					"rustc --crate-name one --out-dir {target}/debug/build/one/1111111111111111/out -C extra-filename=-1111111111111111"
				),
			),
			part(
				2,
				&format!(
					"{target}/debug/build/{script}",
					script = layout.script("two")
				),
			),
		];
		let process_list = process_list(&part_list);
		assert_eq!(process_list.len(), 2);
		let found: Vec<(String, Vec<bool>)> = unit_listing(&project.target())
			.unwrap()
			.iter()
			.map(|unit| {
				let of_process = process_list
					.iter()
					.map(|process| process.is_of(unit))
					.collect();
				(unit.package.clone(), of_process)
			})
			.collect();

		assert_eq!(
			found,
			[
				("one".to_owned(), vec![true, false]),
				("other".to_owned(), vec![false, false]),
				("two".to_owned(), vec![false, true]),
			],
			"{layout:?}"
		);
	}
}

#[test]
fn compiler_and_build_script_start_a_part_and_nothing_else_does() {
	let target = Path::new("/w/target");
	let is_cut = |line: &str| is_compile(&part(1, line).argument_list, target);

	assert!(is_cut("clippy-driver rustc --crate-name one"));
	assert!(is_cut("/w/target/debug/build/two-2/build-script-build"));
	assert!(!is_cut("rustc -vV"));
	assert!(!is_cut("/w/target/debug/deps/one-1"));
	assert!(!is_cut("cc -o build"));
}

#[test]
fn only_cargo_may_look_into_the_repository() {
	let root = Path::new("/work");
	let role = |_: &Path, _: Access| Role::Repository;
	let content = |_: &Path, _: &Metadata| Ok(String::new());
	let place = Place::new(root, &role, &content);
	for (line, is_known) in [("/bin/cargo doc", true), ("git describe", false)] {
		let looking = Part {
			trace: Trace {
				access_map: [("/work/.git/HEAD".into(), Access::Read)].into(),
				unseen_list: vec![Unseen::Repository("/work/.git/HEAD".into())],
				..Trace::default()
			},
			..part(1, line)
		};
		let input = process_list(&[looking])[0].input(&place);
		assert_eq!(input.is_some(), is_known, "{line}");
	}
}
