use crate::project::Project;

#[test]
fn a_process_is_told_apart_from_its_check() {
	let ended = Project::sample().check(&["--full", "--verbose", "word"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	assert_eq!(ended.output.matches("OK word.1 ").count(), 1, "{ended:?}");
	assert_eq!(ended.output.matches("OK word ").count(), 1, "{ended:?}");
}
