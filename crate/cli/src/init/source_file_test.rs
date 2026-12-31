use std::fs;
use std::path::PathBuf;

use app::Exit;

use super::source_file::SourceFile;
use crate::failure::{Failure, Place};
use crate::test_support::sample_repository::SampleRepository;
use crate::test_support::translated_hook::{SOURCE, translated};

fn read(text: &str) -> SourceFile {
	SourceFile::found(&SampleRepository::new(&[(SOURCE, text)], &[]).view)
		.unwrap()
		.unwrap()
}

fn refusal(sample: &SampleRepository) -> Failure {
	SourceFile::found(&sample.view).unwrap_err()
}

#[test]
fn file_that_is_no_yaml_is_refused_with_its_place() {
	for (text, line, column) in [
		("repos:\n- repo: local\n  hooks: [{id: a]\n", 3, 11),
		("repos: []\n<<: word\n", 2, 1),
		("repos: []\n---\nrepos: []\n", 3, 1),
		("repos: *lost\n", 1, 8),
	] {
		let failure = refusal(&SampleRepository::new(&[(SOURCE, text)], &[]));
		assert_eq!(failure.exit, Exit::Config, "{failure:?}");
		assert_eq!(
			failure.place,
			Some(Place {
				column: Some(column),
				line: Some(line),
				path: PathBuf::from(SOURCE),
			}),
			"{text}: {failure:?}"
		);
		assert!(failure.help.is_some(), "{failure:?}");
	}
}

#[test]
fn file_that_is_no_text_is_refused() {
	let sample = SampleRepository::new(&[(SOURCE, "")], &[]);
	fs::write(sample.view.root.join(SOURCE), b"repos: # caf\xe9\n").unwrap();
	let failure = refusal(&sample);
	assert_eq!(failure.exit, Exit::Config);
	assert_eq!(failure.message, "it cannot be read as UTF-8");
	assert_eq!(
		failure.place.map(|place| place.text()),
		Some(SOURCE.to_owned())
	);
}

#[test]
fn repository_without_hook_file_has_no_source() {
	let sample = SampleRepository::new(&[("a.txt", "")], &[]);
	assert_eq!(SourceFile::found(&sample.view), Ok(None));
}

#[test]
fn list_on_top_is_read_as_the_repositories() {
	let hook_text = "- repo: local\n  hooks:\n  - {id: lint, language: system, entry: lint}\n";
	let found = read(hook_text);
	assert!(found.is_bare_list, "{found:?}");
	assert_eq!(
		found.hook_list,
		read(&format!("repos:\n{hook_text}")).hook_list
	);
	let sample = SampleRepository::new(&[(SOURCE, hook_text)], &["lint"]);
	let (draft, _) = sample.drafted();
	assert!(draft.text().contains("[check.lint]"), "{draft:?}");
	assert!(!draft.is_unread, "{draft:?}");
	assert!(
		draft
			.note_list
			.iter()
			.any(|note| note.subject == SOURCE && note.text.contains("without `repos:`")),
		"{draft:?}"
	);
}

#[test]
fn value_that_is_left_empty_is_as_good_as_none() {
	let found = read(concat!(
		"files:\nexclude: ^$\ndefault_stages: ~\nrepos:\n- repo: local\n  hooks:\n",
		"  - {id: lint, args: , entry: , exclude: '', files: ~, stages: null, types: }\n",
	));
	assert_eq!(found.lost_list, []);
	assert_eq!((found.exclude, found.file), (None, None));
	let hook = &found.hook_list[0];
	assert_eq!(hook.argument_list, None);
	assert_eq!(
		(&hook.entry, &hook.exclude, &hook.file),
		(&None, &None, &None)
	);
	assert_eq!((hook.stage_list.len(), hook.type_list.len()), (0, 0));
}

#[test]
fn stage_of_the_file_counts_for_a_hook_without_its_own() {
	let found = read(concat!(
		"default_stages: [pre-push]\nrepos:\n- repo: local\n  hooks:\n",
		"  - id: late\n  - {id: early, stages: [pre-commit]}\n",
	));
	let stage_list: Vec<(&str, &[String])> = found
		.hook_list
		.iter()
		.map(|hook| (hook.id.as_str(), hook.stage_list.as_slice()))
		.collect();
	assert_eq!(
		stage_list,
		[
			("late", &["pre-push".to_owned()][..]),
			("early", &["pre-commit".to_owned()][..]),
		]
	);
}

#[test]
fn word_of_yaml_1_1_is_a_flag() {
	for (word, is_given_file) in [("no", false), ("Off", false), ("yes", true), ("ON", true)] {
		let found = translated(
			&format!(
				"  - id: lint\n    language: system\n    entry: lint\n    files: ^a\n    pass_filenames: {word}\n"
			),
			&[("a.txt", "x\n")],
			&["lint"],
		);
		assert_eq!(
			found.text.contains("\nfile = "),
			is_given_file,
			"{word}: {found:?}"
		);
	}
}
