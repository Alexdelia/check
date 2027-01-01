use std::path::{Path, PathBuf};

use crate::test_support::view;
use crate::{Finding, Guess, GuessRequest, Parsed, ProjectFile, ToolText, guess};

const OUTPUT_BESIDE: &str = "and the output";
const PROJECT_LIST: &[&str] = &[
	".github/workflows/v.yml",
	".github/workflows/w.yml",
	"Dockerfile",
	"Makefile",
	"broken.sh",
	"demo/__init__.py",
	"demo/a.py",
	"demo/broken.py",
	"run.sh",
	"t.md",
	"t.nix",
	"t.toml",
	"t.xml",
	"t.yaml",
	"test_a.py",
	"test_b.py",
];

pub(crate) fn guess_bytes(path_list: &[&str], output: &[u8]) -> Vec<Finding> {
	guess_of(path_list, "/repo", output).finding_list
}

pub(crate) fn guess_in(path_list: &[&str], folder: &str, text: &str) -> Vec<Finding> {
	guess_of(path_list, folder, text.as_bytes()).finding_list
}

fn guess_of(path_list: &[&str], folder: &str, output: &[u8]) -> Guess {
	let list: Vec<PathBuf> = path_list.iter().map(PathBuf::from).collect();
	guess(
		&ToolText::new(output.to_vec(), Vec::new()),
		GuessRequest {
			folder: Path::new(folder),
			project_file: &ProjectFile::new(move || list.clone()),
			root: Path::new("/repo"),
		},
	)
}

pub(crate) fn guessed(text: &str) -> Vec<String> {
	guessed_in(PROJECT_LIST, text)
}

pub(crate) fn guessed_in(path_list: &[&str], text: &str) -> Vec<String> {
	told(guess_of(path_list, "/repo", text.as_bytes()))
}

fn told(guess: Guess) -> Vec<String> {
	let beside = (!guess.finding_list.is_empty() && !guess.is_whole).then_some(OUTPUT_BESIDE);
	let shown_list = view(&Parsed {
		finding_list: guess.finding_list,
		..Parsed::default()
	});
	shown_list
		.into_iter()
		.chain(beside.map(ToOwned::to_owned))
		.chain(guess.left_out.message())
		.collect()
}
