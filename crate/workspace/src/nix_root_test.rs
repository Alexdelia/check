use std::path::PathBuf;

use setting::ShellSetting;

use crate::nix_binding::NixBinding;
use crate::nix_literal::nix_literal_list;
use crate::shell_source::shell_key;
use crate::test_support::{PlainFolder, disk_view};

fn from_root(text: &str) -> Vec<PathBuf> {
	nix_literal_list(text.as_bytes(), &NixBinding::default())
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
		"readFile (self + /word.txt)",
		"readFile (self +\n/word.txt)",
		"readFile (self.sourceInfo.outPath + \"/word.txt\")",
		"readFile ((toString self) + \"/word.txt\")",
		"readFile (\"${self}\" + \"/word.txt\")",
		"let root = self; in readFile (root + \"/word.txt\")",
		"let root = self; in readFile \"${root}/word.txt\"",
		"let root = ../.; in readFile (root + /word.txt)",
		"let inherit (self) outPath; in readFile (outPath + \"/word.txt\")",
		"{ root ? self }: readFile \"${root}/word.txt\"",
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
		"readFile (./. + /word.txt)",
		"readFile ((toString ./.) + \"/word.txt\")",
		"let root = ./.; in readFile \"${root}/word.txt\"",
		"readFile (./. + \"/${name}.txt\")",
		"readFile (./. + name)",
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
		"self + \"a\"",
		"\"\\${self}/a\"",
		"# self + \"/a\"",
		"\"${self.packages.x}/bin/a\"",
	] {
		assert_eq!(from_root(text), [""; 0].map(PathBuf::from), "{text}");
	}
}

#[test]
fn joined_path_that_is_not_understood_takes_the_whole_flake() {
	for expression in [
		"readFile (self + name)",
		"readFile (self + \"/${(name)}\")",
		"readFile \"${self}/${(name)}\"",
		"readFile \"${self}${(name)}\"",
		"let src = lib.cleanSource ../.; in readFile (src + \"/word.txt\")",
		"{ root }: readFile (root + \"/word.txt\")",
		"{ root }: \"${root}/word.txt\"",
		"myself + \"/word.txt\"",
		"root: readFile (root + /word.txt)",
		"{ flake, ... }: readFile \"${flake.place}/word.txt\"",
		"readFile (lib.path.append ../. \"word.txt\")",
		"readFile (concatStringsSep \"/\" [ self \"word.txt\" ])",
		"readFile ((if a then ../. else self) + \"/word.txt\")",
	] {
		for name in ["word.txt", "dx/word.txt", "data/deep/word.txt"] {
			assert!(is_read(expression, name), "{expression} {name}");
		}
	}
}

#[test]
fn sum_of_something_else_takes_nothing() {
	for expression in [
		"[ self ] ++ [ a ]",
		"count + 1",
		"a + b + \"c\"",
		"pkgs.hello + \"/bin/x\"",
		"\"${pkgs.hello}/bin/x\"",
		"let tool = pkgs.hello; in \"${tool}/bin/x\"",
		"map (tool: \"${tool}/bin\") list",
		"{ tool }: \"${tool}/bin/x\"",
		"map (path: hasPrefix root \"${path}/\")",
		"let tool = pkgs.callPackage ./tool.nix { }; in \"${tool}/bin/x\"",
		"\"--root ${self} /word.txt\"",
	] {
		assert!(!is_read(expression, "word.txt"), "{expression}");
	}
}

#[test]
fn argument_is_followed_to_the_file_that_hands_it_over() {
	let is_read_with = |flake: &str| {
		let place = PlainFolder::new(&[
			("flake.nix", flake),
			("dx/shell.nix", "{ place }: \"cp ${place}/word.txt .\""),
			("word.txt", ""),
		]);
		let key = || {
			let setting = ShellSetting::default();
			shell_key(&disk_view(&place.root(), &place.listing()), &setting).unwrap()
		};
		let before = key();
		place.write("word.txt", "edited");
		key() != before
	};
	assert!(is_read_with("import ./dx/shell.nix { place = ./.; }"));
	assert!(is_read_with("import ./dx/shell.nix argument"));
	assert!(!is_read_with(
		"import ./dx/shell.nix { place = pkgs.hello; }"
	));
}
