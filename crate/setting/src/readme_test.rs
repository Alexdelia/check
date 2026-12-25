use crate::FILE_NAME;
use crate::test_support::sample_load::load_repository;

const README: &str = include_str!("../../../README.md");

#[test]
fn sample_of_the_readme_is_accepted() {
	let (_, after) = README.split_once("## check.toml\n\n```toml\n").unwrap();
	let (sample, _) = after.split_once("```").unwrap();

	let project = load_repository(&[(FILE_NAME, sample)]).unwrap();

	assert!(project.check_list.len() > 5);
}
