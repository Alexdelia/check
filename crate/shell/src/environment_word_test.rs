use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufReader, Read as _};
use std::os::unix::ffi::OsStringExt as _;

use tempfile::TempDir;

use crate::environment_word::environment_word;
use crate::printed_env::printed_env;

fn told(word_list: &[&str], variable_list: &[(OsString, OsString)]) -> Option<u8> {
	let argument_list: Vec<OsString> = word_list.iter().map(OsString::from).collect();
	environment_word(&argument_list, variable_list.iter().cloned())
}

#[test]
fn every_byte_of_a_variable_comes_back_from_a_file_without_a_name() {
	let folder = TempDir::new().unwrap();
	let file = folder.path().join("new line\n").join("environment");
	fs::create_dir_all(file.parent().unwrap()).unwrap();
	fs::write(&file, "").unwrap();
	let known = BufReader::new(File::open(&file).unwrap());
	let variable_list = [
		("A", b"line\nline\n=".to_vec()),
		("B", vec![0xff, b'=', 0xfe]),
		("EMPTY", Vec::new()),
		("LARGE", vec![b'x'; 0x20_0000]),
	]
	.map(|(name, value)| (OsString::from(name), OsString::from_vec(value)));

	let exit = told(
		&["check", "_environment", file.to_str().unwrap()],
		&variable_list,
	);
	assert_eq!(exit, Some(0));

	assert!(!file.exists());
	let text: Vec<u8> = known.bytes().map(Result::unwrap).collect();
	assert_eq!(printed_env(&text), variable_list.into_iter().collect());
	assert_eq!(
		told(&["check", "_environment", file.to_str().unwrap()], &[]),
		Some(74),
		"a file with a name is never made"
	);
	assert!(!file.exists());
}

#[test]
fn other_words_are_not_taken() {
	for word_list in [
		["check"].as_slice(),
		&["check", "_environment"],
		&["check", "_environment", "a", "b"],
		&["check", "environment", "a"],
	] {
		assert!(told(word_list, &[]).is_none(), "{word_list:?}");
	}
}

#[test]
fn program_that_is_not_there_or_a_folder_that_is_gone_is_told() {
	let folder = TempDir::new().unwrap();
	let path = |name: &str| folder.path().join(name).to_str().unwrap().to_owned();
	let exit = |output: &str| {
		told(
			&["check", "_environment", output, &path("b"), "/no/program"],
			&[],
		)
	};

	assert_eq!(exit(&path("a")), Some(127));
	assert!(
		fs::read_to_string(folder.path().join("b"))
			.unwrap()
			.starts_with("error: /no/program: No such file")
	);
	assert_eq!(exit(&path("gone/a")), Some(127));
	assert_eq!(
		told(&["check", "_environment", &path("gone/a")], &[]),
		Some(74)
	);
}
