use std::path::{Path, PathBuf};

use crate::nix_binding::NixBinding;
use crate::nix_literal::nix_literal_list;

fn literal_list(text: &str) -> Vec<PathBuf> {
	nix_literal_list(text.as_bytes(), &NixBinding::default())
		.into_iter()
		.map(|literal| {
			assert!(!literal.is_from_root, "{text}");
			literal.path
		})
		.collect()
}

fn assert_named(text: &str, expected: &[&str]) {
	let expected_list: Vec<&Path> = expected.iter().map(Path::new).collect();
	assert_eq!(literal_list(text), expected_list, "{text}");
}

#[test]
fn literal_is_found_in_code_and_in_an_interpolation() {
	assert_named("import ./a.nix { b = ../c/d; }", &["./a.nix", "../c/d"]);
	assert_named("[ ./a.nix ./b+c_d-1.nix ]", &["./a.nix", "./b+c_d-1.nix"]);
	assert_named(
		"x = \"--config ${./yamllint.yaml} ./no\";",
		&["./yamllint.yaml"],
	);
	assert_named(
		"''\n./no ${./b.sh} ${f { x = ./c; }} ./no''",
		&["./b.sh", "./c"],
	);
	assert_named("dx/rust/a.toml", &["dx/rust/a.toml"]);
}

#[test]
fn interpolated_literal_counts_as_its_folder() {
	assert_named("readFile ./${name}.bash", &["./"]);
	assert_named("./script/${name}", &["./script/"]);
	assert_named("./script/pre-${name}.sh + ./z", &["./script/", "./z"]);
	assert_named("./a/${b}/c.nix", &["./a/"]);
}

#[test]
fn comment_text_and_escape_hide_a_literal() {
	assert_named("# ./a\n./b", &["./b"]);
	assert_named("/* ./a\n ./b */ ./c", &["./c"]);
	assert_named("./a/* ./b */", &["./a"]);
	assert_named("\"# ./a\" ./b", &["./b"]);
	assert_named("\"\\${./a} \\\" ./a\" ./b", &["./b"]);
	assert_named("''''${./a} ''' ./a ''\\n '' ./b", &["./b"]);
	assert_named("\"$${./a}\" ./b", &["./b"]);
	assert_named("''cost: $'' ./b", &["./b"]);
	assert_named("\"cost: $\" ./b", &["./b"]);
	assert_named("/* never ends ./a", &[]);
}

#[test]
fn absolute_path_address_and_operator_are_no_literal() {
	assert_named("/etc/passwd ~/x", &[]);
	assert_named("url = https://example.org/a; b = c // d", &[]);
}

#[test]
fn name_with_a_prime_does_not_open_a_text() {
	assert_named("let a' = b''; in ./c", &["./c"]);
}
