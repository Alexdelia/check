use std::path::PathBuf;

use verdict::Subject;

use crate::test_support::{
	Bench, FakeTool, check_of, command_of, failed_name_list, file_list_of, passed_name_list, ran,
};

#[test]
fn strict_yamllint_fails_the_file_with_a_warning() {
	let file_list = ["a.yaml", "b.yaml"].map(|name| Subject::File(PathBuf::from(name)));
	let mut bench = Bench::new(&[], file_list.to_vec());
	bench.check = check_of("[check.yamllint]\nargument = [\"--strict\"]\n");
	bench.command = command_of(&bench.check);
	let judgment = bench.judge(&FakeTool::new(|call| {
		if file_list_of(call).contains(&"b.yaml".to_owned()) {
			ran(
				2,
				"b.yaml:1:1: [warning] missing document start \"---\" (document-start)\n",
			)
		} else {
			ran(0, "")
		}
	}));
	assert_eq!(failed_name_list(&judgment), ["b.yaml"]);
	assert_eq!(passed_name_list(&judgment), ["a.yaml"]);
}
