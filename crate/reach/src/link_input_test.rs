use std::path::PathBuf;

use crate::LinkInput;
use crate::link_input::input;

#[test]
fn shared_library_is_told_by_the_end_of_its_name() {
	for name in ["libz.so", "libz.so.1", "libz.so.1.2", "lib.sort.so"] {
		assert_eq!(
			input(PathBuf::from(name)),
			LinkInput::Shared(PathBuf::from(name))
		);
	}
	for name in [
		"solver-1a2b.solver.3c4d-cgu.0.rcgu.o",
		"x.sort.o",
		"x.so.o",
		"x.so.",
	] {
		assert_eq!(
			input(PathBuf::from(name)),
			LinkInput::Object(PathBuf::from(name))
		);
	}
}
