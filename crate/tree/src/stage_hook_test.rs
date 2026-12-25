use std::fs;
use std::path::PathBuf;
use std::thread;

use capture::{Call, Capture as _, System};

use crate::test_support::{Repository, program_on_path};
use crate::{GitError, StagedFile};

fn commit_fixed_by_its_hook(argument_list: &[&str]) -> (Result<(), GitError>, String) {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.commit("one");
	let pipe = |name: &str| repository.outside(name);
	let make_pipe =
		Call::new("mkfifo", repository.root()).argument_list([pipe("started"), pipe("ended")]);
	assert!(System.run(&make_pipe).unwrap().passed());
	write_waiting_hook(&repository);
	repository.write("file", "2");
	let commit = [&["commit", "--quiet", "--message", "two"], argument_list].concat();
	let staged = thread::scope(|scope| {
		let _committing = scope.spawn(|| repository.run(&commit));
		let index = PathBuf::from(fs::read_to_string(pipe("started")).unwrap());
		repository.write("file", "fixed");
		let repaired = StagedFile {
			content: b"fixed".to_vec(),
			is_executable: false,
			path: "file".into(),
		};
		let staged = repository.git().stage(Some(&index), &[repaired]);
		fs::write(pipe("ended"), "\n").unwrap();
		staged
	});
	(staged, repository.answer(&["show", "HEAD:file"]))
}

fn write_waiting_hook(repository: &Repository) {
	repository.write(
		".git/hooks/pre-commit",
		&format!(
			"#!{bash}\nprintf %s \"$GIT_INDEX_FILE\" >'{started}'\nread -r _ <'{ended}'\n",
			bash = program_on_path("bash").display(),
			ended = repository.outside("ended").display(),
			started = repository.outside("started").display(),
		),
	);
	repository.set_mode(".git/hooks/pre-commit", 0o755);
}

#[test]
fn file_staged_in_the_index_of_a_hook_is_in_its_commit() {
	for argument_list in [["--all"], ["file"]] {
		let (staged, committed) = commit_fixed_by_its_hook(&argument_list);
		staged.unwrap();
		assert_eq!(committed, "fixed", "{argument_list:?}");
	}
}
