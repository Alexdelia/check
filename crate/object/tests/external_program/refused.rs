use object::{Unreadable, object_table};

use crate::workshop::Workshop;

const SOURCE: &str = "static int inner(void) { return 1; } int outer(void) { return inner(); }";

fn compiled(option_list: &[&str]) -> Result<(), Unreadable> {
	let content = Workshop::new().output("part.c", SOURCE, "cc", option_list);
	object_table(&content).map(drop)
}

#[test]
fn only_an_object_with_machine_code_is_read() {
	assert_eq!(compiled(&["-c"]), Ok(()));
	assert_eq!(compiled(&["-c", "-flto"]), Err(Unreadable::LinkTimeCode));
	assert_eq!(compiled(&["-shared", "-fPIC"]), Err(Unreadable::Broken));
}
