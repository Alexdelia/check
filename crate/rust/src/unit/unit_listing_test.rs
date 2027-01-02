use std::path::Path;

use crate::test_support::unit_folder::{NEW, OLD, UnitProject};
use crate::unit::unit_listing::unit_listing;

#[test]
fn both_layouts_of_cargo_give_the_same_units() {
	for layout in [NEW, OLD] {
		let project = UnitProject::new(layout);
		project.compiled("one", "1111111111111111", &["one/src/lib.rs"]);
		project.script_run("two", "2222222222222222", "");
		let mut found: Vec<(String, String, bool, usize)> = unit_listing(&project.target())
			.unwrap()
			.iter()
			.map(|unit| {
				(
					unit.package.clone(),
					unit.hash.clone(),
					unit.is_script_run(),
					unit.output_list.len(),
				)
			})
			.collect();
		found.sort();

		assert_eq!(
			found,
			[
				("one".to_owned(), "1111111111111111".to_owned(), false, 2),
				("two".to_owned(), "2222222222222222".to_owned(), true, 2),
			],
			"{layout:?}"
		);
	}
}

#[test]
fn folder_that_is_absent_holds_no_unit() {
	assert_eq!(unit_listing(Path::new("/nothing/here")).unwrap(), []);
}
