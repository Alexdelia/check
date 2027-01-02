use std::io::ErrorKind;
use std::process;

use crate::descriptor_table::share_descriptors;

const NOBODY: u32 = i32::MAX.cast_unsigned();

#[test]
fn process_shares_its_descriptors_with_itself_and_not_with_nobody() {
	let own = process::id();
	match share_descriptors(own, own) {
		Ok(is_shared) => assert!(is_shared),
		Err(error) => assert!(matches!(
			error.kind(),
			ErrorKind::PermissionDenied | ErrorKind::Unsupported
		)),
	}
	let _error = share_descriptors(own, NOBODY).unwrap_err();
}
