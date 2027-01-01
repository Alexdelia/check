use std::path::PathBuf;

use environment::ImportedSource;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree, WorktreeListing};

use crate::imported_source::ForeignCode;

fn foreign(
	source: &str,
	judged_list: &[(&str, &str)],
	disk_list: &[(&str, &str)],
	untracked: &str,
) -> Option<ForeignCode> {
	let disk = WorktreeListing {
		tree: tree(disk_list),
		untracked_set: [PathBuf::from(untracked)].into(),
	};
	let imported = ImportedSource {
		label: ".venv".to_owned(),
		source: source.into(),
	};
	ForeignCode::find(vec![imported], &tree(judged_list), &disk)
}

fn tree(file_list: &[(&str, &str)]) -> Tree {
	Tree::from_entry_list(
		file_list
			.iter()
			.map(|(path, text)| {
				let entry = Entry {
					id: ObjectId::of_blob(ObjectFormat::Sha1, text.as_bytes()),
					kind: EntryKind::File,
				};
				(PathBuf::from(path), entry)
			})
			.collect(),
	)
}

#[test]
fn only_a_file_that_can_be_imported_refuses() {
	let judged = [("src/own.py", "1"), ("a.sh", "1")];
	for (disk, is_refused) in [
		([("src/own.py", "1"), ("a.sh", "2")].as_slice(), false),
		(
			&[("src/own.py", "1"), ("a.sh", "1"), ("todo.txt", "")],
			false,
		),
		(
			&[("src/own.py", "1"), ("a.sh", "1"), ("src-more/a", "")],
			false,
		),
		(&[("src/own.py", "2"), ("a.sh", "1")], true),
		(
			&[("src/own.py", "1"), ("a.sh", "1"), ("src/new.py", "")],
			true,
		),
		(&[("src/own.py", "1"), ("src/more.py", "")], true),
	] {
		assert_eq!(
			foreign("src", &judged, disk, "").is_some(),
			is_refused,
			"{disk:?}"
		);
		assert_eq!(
			foreign("src/own.py", &judged, disk, "").is_some(),
			disk[0].1 == "2",
			"{disk:?}"
		);
		assert!(foreign("", &judged, disk, "").is_some(), "{disk:?}");
		assert!(
			foreign("build/own", &judged, disk, "").is_some(),
			"{disk:?}"
		);
	}
	assert_eq!(foreign("build/own", &judged, &judged, ""), None);
}

#[test]
fn help_fits_what_differs() {
	let judged = [("src/own.py", "1")];
	let edited = [("src/own.py", "2"), ("src/new.py", "")];
	let new = [("src/own.py", "1"), ("src/new.py", "")];
	assert!(
		foreign("src", &judged, &edited, "src/new.py")
			.unwrap()
			.help()
			.contains("git stash create")
	);
	assert_eq!(
		foreign("src", &judged, &new, "src/new.py").unwrap().help(),
		"git add src/new.py, or move it away"
	);
}
