use crate::test_support::sample_load::{failure, project};

fn warning(line_list: &str) -> String {
	project(&format!("[check.x]\ncommand = [\"x\"]\n{line_list}\n"))
		.warning_list
		.join("\n")
}

#[test]
fn exclude_without_files_tells_an_input_that_leaves_them_out() {
	for (line_list, wanted) in [
		(
			"exclude = [\"log/\"]",
			"input = [\"**\", \"!log/\"] says which do not count",
		),
		(
			"exclude = [{ regex = '^log/' }]",
			"input = [\"**\", \"!<pattern>\"] says which do not count, with a pattern in place of each regex, 'input' takes none",
		),
		(
			"exclude = [\"log/\", { regex = '^x' }]",
			"input = [\"**\", \"!log/\", \"!<pattern>\"] says which do not count, with a pattern in place of each regex, 'input' takes none",
		),
		(
			"exclude = [\"log/\", \"!log/keep\"]",
			"input = [\"**\", \"!<pattern>\"] says which do not count, with patterns that do not match 'log/keep', 'input' gives nothing back",
		),
		(
			"input = [\"src/\", \"!log/\"]\nexclude = [\"log/\"]",
			"input = [\"src/\", \"!log/\"] says which do not count",
		),
	] {
		let told = warning(line_list);
		assert!(told.ends_with(wanted), "{line_list}: {told}");
	}
}

#[test]
fn exclude_of_a_project_preset_tells_an_input_that_loads() {
	for (line_list, wanted) in [
		(
			"exclude = [{ regex = '^log/' }]",
			"input = [\"!<pattern>\"], with a pattern in place of each regex",
		),
		(
			"input = [\"doc/\", \"!log/\"]\nexclude = [\"log/\"]",
			"input = [\"doc/\", \"!log/\"]",
		),
	] {
		let told = failure(&format!("[check.suite]\n{line_list}\n"));
		assert!(told.contains(wanted), "{line_list}: {told}");
		let text = told.split("its input: ").nth(1).unwrap();
		let line = text.split_once(']').unwrap().0;
		assert!(
			project(&format!("[check.suite]\n{line}]\n"))
				.warning_list
				.is_empty(),
			"{told}"
		);
	}
}
