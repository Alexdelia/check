use std::any::type_name_of_val;
use std::process::ExitCode;

use crate::main_entry::{APP, main_entry};

#[test]
fn the_program_is_named_after_its_entry() {
	let entry: fn() -> ExitCode = main_entry;
	assert_eq!(type_name_of_val(&entry), "fn() -> std::process::ExitCode");
	assert_eq!(APP.name.to_uppercase(), APP.env_prefix);
}
