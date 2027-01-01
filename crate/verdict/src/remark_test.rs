use crate::Remark;

#[test]
fn findings_in_excluded_files_are_counted() {
	assert_eq!(
		Remark::left_out("mypy", 1).message,
		"mypy: 1 finding in files that 'exclude' takes away"
	);
	assert_eq!(
		Remark::left_out("mypy", 2).message,
		"mypy: 2 findings in files that 'exclude' takes away"
	);
}
