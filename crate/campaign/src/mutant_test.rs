use std::collections::BTreeSet;

use crate::mutant::{MutantKind, mutant};
use crate::random::Random;
use crate::token::token_list;

const TEXT: &str = "fn sum(left: u8) -> bool {\n\t// adds \u{e9}\n\tlet other = \"it\\\"s\";\n\tleft + 41 >= 9 && true\n}\n";

#[test]
fn the_tokens_are_the_whole_text() {
	for text in [TEXT, "", "\u{1f600}\"open", "a\r\n\t\u{0}", "\"\u{e9}\\\""] {
		let joined: String = token_list(text).iter().map(|token| token.text).collect();
		assert_eq!(joined, text);
	}
}

#[test]
fn a_mutant_is_never_the_same_text() {
	let mut what_set = BTreeSet::new();
	for step in 0..400 {
		let mut random = Random::of_step(5, step);
		let found = mutant(TEXT, MutantKind::Any, &mut random).expect("no mutant");
		assert_ne!(found.content, TEXT, "{what}", what = found.what);
		let _: bool = what_set.insert(found.what);
	}
	for wanted in [
		"line 2: `// adds \u{e9}` to `// adds \u{e9} changed`",
		"line 4: `+` to `-`",
		"line 4: `41` to `42`",
		"line 4: `>=` to `>`",
		"line 4: `true` to `false`",
		"line 4: gone",
		"line 4: twice",
	] {
		assert!(what_set.contains(wanted), "{wanted}: {what_set:?}");
	}
}

#[test]
fn a_mutant_of_the_same_size_keeps_the_size() {
	for step in 0..200 {
		let mut random = Random::of_step(6, step);
		if let Some(found) = mutant(TEXT, MutantKind::SameSize, &mut random) {
			assert_eq!(found.content.len(), TEXT.len());
			assert_ne!(found.content, TEXT);
		}
	}
}

#[test]
fn an_empty_text_has_no_mutant() {
	let mut random = Random::of_step(1, 1);
	assert_eq!(mutant("", MutantKind::Any, &mut random), None);
	assert_eq!(mutant("\n\n", MutantKind::SameSize, &mut random), None);
}
