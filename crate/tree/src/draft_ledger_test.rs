use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::{DraftLedger, Entry, EntryKind, ObjectFormat, ObjectId, Tree};

const DRAFT: &str = ".check-1-abcdef";
const HELD: &str = ".check-1-abcdef.held";

struct Bench {
	folder: TempDir,
	ledger: DraftLedger,
}

impl Bench {
	fn abandoned(&self, name_list: &[&str]) {
		let page = self.ledger.page().unwrap();
		for name in name_list {
			page.add(&self.path(name)).unwrap();
			self.write(name);
		}
		drop(page);
	}

	fn has(&self, name: &str) -> bool {
		self.path(name).exists()
	}

	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let ledger = DraftLedger::new(folder.path().join("cache/draft"));
		fs::create_dir_all(folder.path().join("work/sub")).unwrap();
		Self { folder, ledger }
	}

	fn page_count(&self) -> usize {
		fs::read_dir(self.folder.path().join("cache/draft")).map_or(0, Iterator::count)
	}

	fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join("work").join(name)
	}

	fn sweep(&self) {
		self.ledger.sweep(&self.path(""), &|| Some(Tree::default()));
	}

	fn write(&self, name: &str) {
		fs::write(self.path(name), name).unwrap();
	}
}

fn tree_of(name: &str) -> Tree {
	let entry = Entry {
		id: ObjectId::of_blob(ObjectFormat::Sha1, b""),
		kind: EntryKind::File,
	};
	Tree::from_entry_list(vec![(name.into(), entry)])
}

#[test]
fn only_a_listed_draft_is_swept() {
	let bench = Bench::new();
	bench.write(".check-2024-report");
	bench.write(".check-99999999-abcdef");
	bench.abandoned(&[DRAFT, "sub/.check-1-fedcba"]);
	bench.sweep();
	assert!(!bench.has(DRAFT));
	assert!(!bench.has("sub/.check-1-fedcba"));
	assert!(bench.has(".check-2024-report"));
	assert!(bench.has(".check-99999999-abcdef"));
	assert_eq!(bench.page_count(), 0);
}

#[test]
fn draft_of_a_living_run_stays() {
	let bench = Bench::new();
	let page = bench.ledger.page().unwrap();
	page.add(&bench.path(DRAFT)).unwrap();
	bench.write(DRAFT);
	bench.sweep();
	assert!(bench.has(DRAFT));
	assert!(bench.ledger.living_set().contains(&bench.path(DRAFT)));
	drop(page);
	assert_eq!(bench.ledger.living_set().len(), 0);
	assert_eq!(bench.ledger.listed_set().len(), 1);
	bench.sweep();
	assert!(!bench.has(DRAFT));
}

#[test]
fn tracked_file_is_never_swept() {
	let bench = Bench::new();
	bench.abandoned(&[DRAFT]);
	bench.ledger.sweep(&bench.path(""), &|| None);
	assert!(bench.has(DRAFT));
	assert_eq!(bench.page_count(), 1);
	bench
		.ledger
		.sweep(&bench.path(""), &|| Some(tree_of(DRAFT)));
	assert!(bench.has(DRAFT));
	assert_eq!(bench.page_count(), 0);
}

#[test]
fn draft_of_another_worktree_waits_for_its_own_sweep() {
	let bench = Bench::new();
	bench.abandoned(&[DRAFT, "sub/.check-1-fedcba"]);
	bench
		.ledger
		.sweep(&bench.path("sub"), &|| Some(Tree::default()));
	assert!(bench.has(DRAFT));
	assert!(!bench.has("sub/.check-1-fedcba"));
	bench.sweep();
	assert!(!bench.has(DRAFT));
	assert_eq!(bench.page_count(), 0);
}

#[test]
fn draft_of_a_nested_worktree_waits_for_its_own_sweep() {
	let bench = Bench::new();
	bench.write("sub/.git");
	bench.abandoned(&["sub/.check-1-fedcba"]);
	bench.sweep();
	assert!(bench.has("sub/.check-1-fedcba"));
	bench
		.ledger
		.sweep(&bench.path("sub"), &|| Some(Tree::default()));
	assert!(!bench.has("sub/.check-1-fedcba"));
}

#[test]
fn held_file_is_swept_only_while_another_name_has_its_content() {
	let bench = Bench::new();
	let page = bench.ledger.page().unwrap();
	bench.write("a");
	page.add(&bench.path(HELD)).unwrap();
	fs::hard_link(bench.path("a"), bench.path(HELD)).unwrap();
	drop(page);
	bench.sweep();
	assert!(!bench.has(HELD));
	bench.abandoned(&[HELD]);
	bench.sweep();
	assert!(bench.has(HELD));
}

#[test]
fn listed_path_that_is_no_draft_is_never_swept() {
	let bench = Bench::new();
	bench.abandoned(&["a.txt", ".check-1-abcdef.txt"]);
	bench.sweep();
	assert!(bench.has("a.txt"));
	assert!(bench.has(".check-1-abcdef.txt"));
}

#[test]
fn file_that_is_there_is_never_listed() {
	let bench = Bench::new();
	bench.write(DRAFT);
	let page = bench.ledger.page().unwrap();
	let refused = page.add(&bench.path(DRAFT)).unwrap_err();
	assert_eq!(refused.kind(), ErrorKind::AlreadyExists);
	assert_eq!(bench.ledger.listed_set().len(), 0);
}

#[test]
fn page_goes_with_its_run_and_two_runs_have_their_own() {
	let bench = Bench::new();
	let page_list = [bench.ledger.page().unwrap(), bench.ledger.page().unwrap()];
	assert_eq!(bench.page_count(), page_list.len());
	drop(page_list);
	assert_eq!(bench.page_count(), 0);
}

#[test]
fn cut_record_names_no_file() {
	let bench = Bench::new();
	bench.write("sub/.check-1-abcdef");
	let cut = bench.path("sub/.check-1-abcdef");
	let folder = bench.folder.path().join("cache/draft");
	fs::create_dir_all(&folder).unwrap();
	fs::write(folder.join("cut"), cut.to_str().unwrap()).unwrap();
	assert_eq!(bench.ledger.listed_set().len(), 0);
	bench.sweep();
	assert!(cut.exists());
}
