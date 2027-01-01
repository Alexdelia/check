use crate::checker::Bench;

#[test]
fn an_honest_checker_is_not_blamed() {
	let bench = Bench::new(":");
	let walked = bench.walk("work", 3, &["--seed", "12"]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	let record_list = bench.record_list("work");
	assert_eq!(record_list.len(), 4);
	assert!(
		record_list
			.iter()
			.any(|record| record["answer"]["passed"] == false),
		"no edit made the suite red: {walked:?}"
	);
	let report = bench.campaign(&["report", "work"]);
	assert_eq!(report.code, Some(0_i32), "{report:?}");
	assert!(
		report
			.output
			.contains("| plan | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 7 | 7 | 7 |"),
		"{report:?}"
	);
	assert!(report.output.contains("programs started"), "{report:?}");
}
