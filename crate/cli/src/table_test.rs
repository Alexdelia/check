use ui::resource::value;
use ui::{Plain, Serializer as _, THEME};

use crate::table::{Cell, line_list};

fn shown(row_list: &[&[&str]]) -> Vec<String> {
	let cell_list: Vec<Vec<Cell>> = row_list
		.iter()
		.map(|row| row.iter().map(|text| Cell::new(value(text))).collect())
		.collect();
	line_list(&cell_list)
		.iter()
		.map(|line| Plain::new(&THEME).line(line))
		.collect()
}

#[test]
fn columns_line_up_and_the_last_has_no_padding() {
	assert_eq!(
		shown(&[&["a", "long", "x"], &["word", "b", "yy"]]),
		["a     long  x", "word  b     yy"]
	);
}

#[test]
fn a_short_row_ends_where_its_text_ends() {
	assert_eq!(shown(&[&["wide text", "b"], &["a"]]), ["wide text  b", "a"]);
}

#[test]
fn no_row_shows_nothing() {
	assert_eq!(shown(&[]), Vec::<String>::new());
}
