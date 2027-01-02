use crate::HookSetting;
use crate::test_support::sample_load::failure;

fn protected_list(protect_list: &[&str], branch_list: &[&str]) -> Vec<String> {
	let setting = HookSetting {
		protect_list: protect_list.iter().copied().map(str::to_owned).collect(),
		..HookSetting::default()
	};
	branch_list
		.iter()
		.filter(|branch| setting.protects(branch))
		.map(|branch| (*branch).to_owned())
		.collect()
}

#[test]
fn a_name_is_that_branch_and_a_pattern_every_branch_it_matches() {
	let branch_list = [
		"main",
		"work/main",
		"main/a",
		"release/1",
		"release/1/a",
		"release/2",
		"release-1",
		"release",
	];
	for (protect_list, expected) in [
		(&[][..], &[][..]),
		(&["main"], &["main"]),
		(&["release/*"], &["release/1", "release/2"]),
		(&["release/"], &["release/1", "release/1/a", "release/2"]),
		(&["release-*", "main"], &["main", "release-1"]),
		(&["release/**", "!release/1"], &["release/2"]),
		(&["*"], &branch_list),
	] {
		assert_eq!(protected_list(protect_list, &branch_list), expected);
	}
}

#[test]
fn a_pattern_that_is_none_is_an_error_at_its_place() {
	for (text, cause) in [
		("[\"main\", \"a[\"]", "pattern 'a[' "),
		("[\"!main\"]", "only holds patterns starting with '!'"),
	] {
		let error = failure(&format!("[hook]\nprotect = {text}\n"));
		assert!(error.contains(cause), "{error}");
	}
}
