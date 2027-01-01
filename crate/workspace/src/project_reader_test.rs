use std::path::{Path, PathBuf};

use crate::project_reader::ProjectReader;
use crate::shared_content::SharedContent;
use crate::test_support::{PlainFolder, disk_view};

#[test]
fn target_only_the_disk_holds_leads_to_its_modules() {
	let place = PlainFolder::new(&[
		("check.toml", "preset = [\"rustfmt\"]\n"),
		(
			"Cargo.toml",
			"[package]\nname = \"a\"\nedition = \"2021\"\n",
		),
		("src/lib.rs", ""),
		("tests/common/mod.rs", ""),
	]);
	let listing = place.listing();
	place.write("tests/made.rs", "mod common;");
	let root = place.root();
	let reader = ProjectReader {
		file: Path::new("check.toml"),
		shared: SharedContent::default(),
	};
	let project = reader.project(&disk_view(&root, &listing), None).unwrap();
	let path_set = project.check_list[0].file.path_set.as_ref().unwrap();
	let found_list: Vec<&PathBuf> = path_set.iter().collect();
	assert_eq!(
		found_list,
		[Path::new("src/lib.rs"), Path::new("tests/common/mod.rs")]
	);
}
