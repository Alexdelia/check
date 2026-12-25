use std::path::PathBuf;

use setting::ShellSetting;

use crate::nix_literal::nix_literal_list;
use crate::shell_source::shell_key;
use crate::test_support::{PlainFolder, disk_view};

fn from_root(text: &str) -> Vec<PathBuf> {
	nix_literal_list(text.as_bytes())
		.into_iter()
		.filter(|literal| literal.is_from_root)
		.map(|literal| literal.path)
		.collect()
}

fn is_read(expression: &str, name: &str) -> bool {
	let place = PlainFolder::new(&[
		("flake.nix", "import ./dx/shell.nix"),
		("dx/shell.nix", expression),
		("word.txt", ""),
		("dx/word.txt", ""),
		("data/deep/word.txt", ""),
	]);
	let key = || {
		let setting = ShellSetting::default();
		shell_key(&disk_view(&place.root(), &place.listing()), &setting).unwrap()
	};
	let before = key();
	place.write(name, "edited");
	key() != before
}

#[test]
fn file_named_from_the_root_is_a_file_of_the_shell() {
	for expression in [
		"readFile (self + \"/word.txt\")",
		"readFile (self+\"/word.txt\")",
		"readFile (self\n\t+ ''/word.txt'')",
		"readFile (self.outPath + \"/word.txt\")",
		"readFile (inputs.self + \"/word.txt\")",
		"readFile (../. + \"/word.txt\")",
		"readFile \"${self}/word.txt\"",
		"readFile \"${ self }/word.txt\"",
		"readFile \"${self.outPath}/word.txt\"",
		"readFile \"${../.}/word.txt\"",
		"readFile \"${toString ../.}/word.txt\"",
		"\"tool --config ${self}/word.txt --quiet\"",
		"''\n\ttool ${self}/word.txt\n''",
	] {
		assert!(is_read(expression, "word.txt"), "{expression}");
		assert!(!is_read(expression, "dx/word.txt"), "{expression}");
	}
}

#[test]
fn file_named_from_the_folder_of_the_nix_file_is_a_file_of_the_shell() {
	for expression in [
		"readFile (./. + \"/word.txt\")",
		"readFile \"${./.}/word.txt\"",
	] {
		assert!(is_read(expression, "dx/word.txt"), "{expression}");
		assert!(!is_read(expression, "word.txt"), "{expression}");
	}
}

#[test]
fn folder_named_from_the_root_counts_whole() {
	for expression in [
		"self + \"/data\"",
		"\"${self}/data/\"",
		"self + \"/data/${name}\"",
		"self + \"/data/deep/wo\" + \"rd.txt\"",
		"\"${self}/data/${name}.txt\"",
	] {
		assert!(is_read(expression, "data/deep/word.txt"), "{expression}");
		assert!(!is_read(expression, "word.txt"), "{expression}");
	}
}

#[test]
fn other_use_of_the_root_names_nothing() {
	for text in [
		"{ self, nixpkgs }: self.packages.x",
		"myself + \"/a\"",
		"self + \"a\"",
		"\"\\${self}/a\"",
		"# self + \"/a\"",
		"\"${self.packages.x}/bin/a\"",
	] {
		assert_eq!(from_root(text), [""; 0].map(PathBuf::from), "{text}");
	}
}
