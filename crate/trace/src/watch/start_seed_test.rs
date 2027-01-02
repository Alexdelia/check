use std::process;

use crate::watch::start_seed::start_seed;

#[test]
fn process_keeps_its_seed_until_a_program_begins() {
	let own = start_seed(process::id());
	assert!(own.is_some());
	assert_eq!(start_seed(process::id()), own);
	assert_eq!(start_seed(i32::MAX.cast_unsigned()), None);
}
