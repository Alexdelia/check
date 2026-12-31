use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use trace::Trace;

use crate::writer::{Suspicion, Witness, Writer};

const WRITTEN: &str = r#"openat(AT_FDCWD, "ROOT/index", O_WRONLY|O_CREAT|O_TRUNC, 0666) = 3"#;
const WRITTEN_BY_LINK: &str = r#"openat(AT_FDCWD, "ROOT/link", O_WRONLY|O_TRUNC) = 3"#;
const READ: &str = r#"openat(AT_FDCWD, "ROOT/note", O_RDONLY) = 3"#;
const GONE: &str = r#"newfstatat(AT_FDCWD, "ROOT/gone", 0x7ffd, AT_SYMLINK_NOFOLLOW) = -1 ENOENT (No such file or directory)"#;
const KEPT: &str = r#"openat(AT_FDCWD, "ROOT/index", O_WRONLY|O_CREAT, 0666) = 3"#;
const REMOVED: &str = r#"rename("ROOT/part", "ROOT/other") = 0"#;

fn path_set(name_list: &[&str]) -> BTreeSet<PathBuf> {
	name_list.iter().map(PathBuf::from).collect()
}

fn trace(root: &Path, line_list: &[&str]) -> Arc<Trace> {
	let text: String = line_list
		.iter()
		.map(|line| ["7 ", line, "\n"].concat())
		.chain(["7 +++ exited with 0 +++\n".to_owned()])
		.collect::<Vec<_>>()
		.concat()
		.replace("ROOT", root.to_str().unwrap());
	Arc::new(Trace::read(Cursor::new(text.into_bytes()), root).unwrap())
}

fn writer(line_list: &[&str], is_whole: bool, name: &str) -> Writer {
	writer_after(line_list, is_whole, name, Suspicion::default())
}

fn writer_after(line_list: &[&str], is_whole: bool, name: &str, before: Suspicion) -> Writer {
	let folder = tempfile::tempdir().unwrap();
	let root = folder.path().join("work");
	fs::create_dir_all(root.join("part")).unwrap();
	for file in ["index", "note", "part/a"] {
		fs::write(root.join(file), "").unwrap();
	}
	symlink("index", root.join("link")).unwrap();
	Witness::Trace {
		is_whole,
		root: root.clone(),
		trace: trace(&root, line_list),
	}
	.writer(&Suspicion {
		path_set: path_set(&[name]),
		..before
	})
}

#[test]
fn file_that_the_check_wrote_is_its_own() {
	for line in [WRITTEN, WRITTEN_BY_LINK] {
		assert_eq!(writer(&[line], true, "index").own_set, path_set(&["index"]));
		assert_eq!(writer(&[line], true, "index").foreign_set, path_set(&[]));
	}
}

#[test]
fn file_that_the_check_never_looked_at_was_written_by_somebody_else() {
	assert_eq!(
		writer(&[WRITTEN], true, "note").foreign_set,
		path_set(&["note"])
	);
}

#[test]
fn file_that_the_check_only_looked_at_has_no_known_writer() {
	let found = writer(&[READ], true, "note");

	assert_eq!(found.foreign_set, path_set(&[]));
	assert_eq!(found.own_set, path_set(&[]));
	assert!(found.is_settled);
	assert_eq!(found.unknown_set(&path_set(&["note"])), path_set(&["note"]));
}

#[test]
fn file_below_a_folder_that_the_check_moved_has_no_known_writer() {
	assert_eq!(
		writer(&[REMOVED], true, "part/a").foreign_set,
		path_set(&[])
	);
}

#[test]
fn run_that_does_not_do_all_its_work_proves_nothing_about_others() {
	assert_eq!(writer(&[WRITTEN], false, "note").foreign_set, path_set(&[]));
}

#[test]
fn own_write_of_an_earlier_run_beats_what_was_not_seen_later() {
	let earlier = Writer {
		own_set: path_set(&["index"]),
		..Writer::default()
	};
	let later = Writer {
		foreign_set: path_set(&["index", "note"]),
		..Writer::default()
	};
	let found = later.beside(&earlier);

	assert_eq!(found.own_set, path_set(&["index"]));
	assert_eq!(found.foreign_set, path_set(&["note"]));
}

#[test]
fn file_that_was_only_opened_for_writing_is_own_and_not_replaced() {
	for (line, expected) in [
		(KEPT, path_set(&[])),
		(WRITTEN, path_set(&["index"])),
		(WRITTEN_BY_LINK, path_set(&["index"])),
	] {
		let found = writer(&[line], true, "index");

		assert_eq!(found.own_set, path_set(&["index"]), "{line}");
		assert_eq!(found.replaced_set, expected, "{line}");
	}
}

#[test]
fn file_that_changes_beside_each_run_has_no_known_writer() {
	let changed = path_set(&["note"]);
	let found = |before_set: &BTreeSet<PathBuf>, now_set: &BTreeSet<PathBuf>| {
		let suspicion = Suspicion {
			before: before_set.clone(),
			now: now_set.clone(),
			..Suspicion::default()
		};
		writer_after(&[WRITTEN], true, "note", suspicion).foreign_set
	};

	assert_eq!(found(&changed, &path_set(&[])), changed);
	assert_eq!(found(&changed, &changed), path_set(&[]));
}

#[test]
fn file_that_is_gone_and_looked_for_was_lost_by_the_check() {
	let before = Suspicion {
		before: path_set(&["gone"]),
		..Suspicion::default()
	};
	let lost =
		|line: &str, suspicion: Suspicion| writer_after(&[line], true, "gone", suspicion).lost_set;

	assert_eq!(lost(GONE, before.clone()), path_set(&["gone"]));
	assert_eq!(lost(READ, before), path_set(&[]));
	assert_eq!(lost(GONE, Suspicion::default()), path_set(&[]));
}
