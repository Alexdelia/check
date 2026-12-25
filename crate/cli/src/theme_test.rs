use engine::{Message, message};
use ui::test_support::{
	LEAF_PATH_LIST, PLAIN_KEY_LIST, catalog, sample_list, theme_coverage, theme_meaning,
};
use ui::{Fragment, Leaf as _};

use crate::main_entry::THEME;

fn every_sample() -> Vec<(&'static str, Fragment)> {
	let mut every = sample_list();
	every.push(("message", message("why the check failed")));
	every
}

#[test]
fn every_meaning_keeps_its_color() {
	theme_meaning(THEME);
}

#[test]
fn every_entry_has_a_sample() {
	theme_coverage(
		THEME,
		&every_sample(),
		PLAIN_KEY_LIST,
		&[LEAF_PATH_LIST, &[Message::PATH]].concat(),
	);
}

#[test]
fn the_core_catalog_looks_the_same() {
	assert_eq!(
		catalog(THEME, &sample_list()),
		catalog(&ui::THEME, &sample_list())
	);
}
