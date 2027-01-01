use crate::brief_helper::names_helper;

#[test]
fn helper_of_a_python_program_is_known_by_its_words() {
	for (text, expected) in [
		(
			"python3\0-s\0-c\0from multiprocessing.resource_tracker import main;main(3)\0",
			true,
		),
		(
			"python3\0-c\0from multiprocessing.spawn import spawn_main; spawn_main()\0",
			false,
		),
		("python3\0resource_tracker.py\0", false),
		("", false),
	] {
		assert_eq!(names_helper(text.as_bytes()), expected, "{text:?}");
	}
}
