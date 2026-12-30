use crate::test_support::bench::Bench;

const SETTING: &str =
	"[check.a]\ncommand = [\"x\"]\n[check.quiet]\ncommand = [\"y\"]\nenable = false\n";

fn message(bench: &Bench) -> String {
	bench.try_plan().unwrap_err().to_string()
}

#[test]
fn check_that_is_turned_off_can_be_skipped_but_not_asked() {
	let mut bench = Bench::new(SETTING, &[]);
	bench.option.skip_list = vec!["quiet".to_owned()];
	assert_eq!(bench.outcome(), ["a run project: new"]);

	bench.option.skip_list = vec!["other".to_owned()];
	assert_eq!(message(&bench), "no check is named 'other'");

	bench.option.skip_list.clear();
	bench.option.name_list = vec!["quiet".to_owned()];
	assert_eq!(message(&bench), "no check is named 'quiet'");
}
