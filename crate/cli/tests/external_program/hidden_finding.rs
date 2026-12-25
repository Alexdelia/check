use crate::project::Project;

const SETTING: &str = "[check.many]\ncommand = [\"bash\", \"-c\", \"for line in {1..40}; do echo data.txt:$line:1: error: odd $line; done; exit 1\"]\ninput = [\"data.txt\"]\nparser = \"gcc\"\n";

#[test]
fn the_printed_command_names_1_run_even_after_another_in_the_same_second() {
	let project = Project::new(&[("check.toml", SETTING), ("data.txt", "x\n")]);
	let shown_list = [(); 3].map(|()| project.check(&["--full"]));
	for shown in &shown_list {
		let (_, after) = shown
			.output
			.split_once("check report --all ")
			.unwrap_or_else(|| panic!("{shown:?}"));
		let name = after.lines().next().unwrap_or_default();
		let report = project.check(&["report", "--all", name]);
		assert_ne!(report.code, Some(64_i32), "{report:?}");
		assert!(report.output.contains("odd 40"), "{report:?}");
	}
}
