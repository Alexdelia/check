use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt as _;

use crate::Applied;
use crate::draft::{draft, has_other_name, held};
use crate::test_support::project::Project;

#[test]
fn draft_is_listed_while_it_exists_and_private() {
	let project = Project::new(&[("a.lua", "a\n")]);
	let page = project.place().ledger.page().unwrap();
	let written = draft(project.root(), b"b\n", &page).unwrap();
	let kept = held(&project.root().join("a.lua"), project.root(), &page).unwrap();
	let listed_set = project.place().ledger.living_set();
	assert_eq!(listed_set.len(), 2);
	assert!(listed_set.contains(written.to_path_buf().as_path()));
	assert!(listed_set.contains(kept.to_path_buf().as_path()));
	assert_eq!(fs::metadata(&written).unwrap().mode() & 0o777, 0o600);
}

#[test]
fn change_without_a_list_of_drafts_is_refused_and_leaves_the_file() {
	let project = Project::new(&[("a.lua", "a\n")]);
	fs::write(project.root().with_file_name("draft"), "no folder").unwrap();
	let refused = project.change("a.lua", "a\n", "b\n").apply(project.place());
	assert_eq!(refused.unwrap_err().kind(), ErrorKind::AlreadyExists);
	assert_eq!(project.read("a.lua"), b"a\n");
}

#[test]
fn user_file_named_like_a_draft_stays() {
	let project = Project::new(&[
		("a.lua", "a\n"),
		(".check-2024-report", "mine"),
		(".check-99999999-abcdef", "mine"),
	]);
	let end = project.change("a.lua", "a\n", "b\n").apply(project.place());
	assert_eq!(end.unwrap(), Applied::Written);
	assert_eq!(project.read(".check-2024-report"), b"mine");
	assert_eq!(project.read(".check-99999999-abcdef"), b"mine");
}

#[test]
fn name_held_by_a_repair_is_no_other_name() {
	let project = Project::new(&[("a.lua", "a\n")]);
	let place = project.root().join("a.lua");
	let ledger = project.place().ledger;
	let has_other = || has_other_name(project.root(), &fs::metadata(&place).unwrap(), ledger);
	assert!(!has_other());

	let page = ledger.page().unwrap();
	let kept = held(&place, project.root(), &page).unwrap();
	assert!(!has_other());
	drop(kept);

	fs::hard_link(&place, project.root().join(".check-1-aaaaaa.held")).unwrap();
	assert!(has_other());
}
