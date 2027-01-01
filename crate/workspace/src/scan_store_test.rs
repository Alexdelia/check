use std::fs;
use std::path::Path;

use setting::{ScanMemory as _, ScanQuestion, SourceQuestion};

use crate::scan_store::ScanStore;
use crate::test_support::{PlainFolder, disk_view};

const SOURCE: &str = "src/lib.rs";

fn recalled(place: &PlainFolder, candidate_list: &[&str], is_exact: bool) -> Option<Vec<u8>> {
	with_store(place, candidate_list, is_exact, |store, question| {
		store.recall(question)
	})
}

#[test]
fn answer_of_another_rule_is_no_answer() {
	let place = PlainFolder::new(&[(SOURCE, "one")]);
	with_store(&place, &[], false, |store, question| {
		store.keep(question, b"answer");
		let changed = ScanQuestion {
			rule_text_list: &["changed"],
			..*question
		};
		assert_eq!(store.recall(question), Some(b"answer".to_vec()));
		assert_eq!(store.recall(&changed), None);
	});
}

fn with_store<Output>(
	place: &PlainFolder,
	candidate_list: &[&str],
	is_exact: bool,
	work: impl FnOnce(&ScanStore<'_>, &ScanQuestion<'_>) -> Output,
) -> Output {
	let root = place.root();
	let listing = place.listing();
	let folder = root.join("cache");
	let path_list: Vec<&Path> = candidate_list.iter().map(Path::new).collect();
	work(
		&ScanStore {
			folder: Some(&folder),
			view: disk_view(&root, &listing),
		},
		&ScanQuestion {
			candidate_list: &path_list,
			is_exact,
			rule_text_list: &["rule"],
			source_list: &[Path::new(SOURCE)],
		},
	)
}

#[test]
fn answer_is_only_for_the_same_sources_names_and_rule() {
	let place = PlainFolder::new(&[(SOURCE, "one"), ("a.md", "")]);
	with_store(&place, &["a.md"], false, |store, question| {
		store.keep(question, b"answer");
	});

	assert_eq!(recalled(&place, &["a.md"], false), Some(b"answer".to_vec()));
	assert_eq!(recalled(&place, &["a.md"], true), None);
	assert_eq!(recalled(&place, &["a.md", "b.md"], false), None);
	place.write("a.md", "edited");
	assert!(recalled(&place, &["a.md"], false).is_some());
	place.write(SOURCE, "two");
	assert_eq!(recalled(&place, &["a.md"], false), None);
}

#[test]
fn damaged_answer_is_no_answer() {
	let place = PlainFolder::new(&[(SOURCE, "one")]);
	with_store(&place, &[], false, |store, question| {
		store.keep(question, b"answer");
	});
	let file = fs::read_dir(place.path("cache"))
		.unwrap()
		.next()
		.unwrap()
		.unwrap()
		.path();
	let whole = fs::read(&file).unwrap();

	fs::write(&file, whole.split_last().unwrap().1).unwrap();

	assert_eq!(recalled(&place, &[], false), None);
}

#[test]
fn source_behind_a_link_is_never_kept() {
	let place = PlainFolder::new(&[("real.rs", "one"), ("src/other", "")]);
	place.link(SOURCE, "../real.rs");
	with_store(&place, &[], false, |store, question| {
		store.keep(question, b"answer");
	});

	assert_eq!(recalled(&place, &[], false), None);
	assert!(!place.path("cache").exists());
}

#[test]
fn each_source_has_an_answer_of_its_own() {
	let place = PlainFolder::new(&[("a.rs", "a"), ("b.rs", "b"), ("real", "c")]);
	place.link("c.rs", "real");
	let path_list = ["a.rs", "b.rs", "c.rs"].map(Path::new);
	let question = SourceQuestion {
		rule_text_list: &["rule"],
		source_list: &path_list,
	};
	let recalled = || with_store(&place, &[], false, |store, _| store.recall_each(&question));
	assert_eq!(recalled(), [None, None, None]);
	with_store(&place, &[], false, |store, _| {
		store.keep_each(&question, &[Some(b"1".to_vec()), None, Some(b"3".to_vec())]);
	});
	assert_eq!(recalled(), [Some(b"1".to_vec()), None, None]);
	place.write("b.rs", "a");
	assert_eq!(recalled(), [Some(b"1".to_vec()), Some(b"1".to_vec()), None]);
	place.write("a.rs", "edited");
	with_store(&place, &[], false, |store, _| {
		store.keep_each(&question, &[Some(b"4".to_vec()), None, None]);
	});
	place.write("b.rs", "b");
	assert_eq!(recalled(), [Some(b"4".to_vec()), None, None]);
	place.write("a.rs", "a");
	assert_eq!(recalled(), [Some(b"1".to_vec()), None, None]);
}
