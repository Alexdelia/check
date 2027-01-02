use std::fs;

use crate::checker::Bench;

const MADE: &str = "mode=plain\n";

fn bench() -> Bench {
	let bench = Bench::new(":");
	bench.changed("plan.toml", "text = \"mode=plain\\n\"\n", "");
	bench.changed(
		"plan.toml",
		"[[ignored]]",
		"prepare = [[\"bash\", \"-c\", \"echo mode=plain >.env\"]]\n\n[[ignored]]",
	);
	bench
}

#[test]
fn an_input_that_a_command_made_is_edited_and_comes_back() {
	let bench = bench();
	let walked = bench.walk("work", 1, &["--seed", "18"]);
	assert_eq!(walked.code, Some(0_i32), "{walked:?}");
	let text_list: Vec<String> = bench
		.record_list("work")
		.iter()
		.flat_map(|record| {
			record["step"]["change_list"]
				.as_array()
				.expect("no list")
				.clone()
		})
		.filter(|change| change["write"]["path"] == ".env")
		.map(|change| change["write"]["content"].to_string())
		.collect();
	assert!(
		text_list
			.iter()
			.any(|text| text.starts_with("\"mode=plain\\n\\n# ")),
		"{text_list:?}"
	);
	bench.write("work/check/repo/.env", "mode=other\n");
	let resumed = bench.walk("work", 1, &["--resume", "--seed", "18"]);
	assert_eq!(resumed.code, Some(0_i32), "{resumed:?}");
	let kept = fs::read_to_string(bench.path("work/check/made/.env")).expect("not kept");
	assert_eq!(kept, MADE);
}

#[test]
fn an_input_that_no_command_made_ends_the_walk() {
	let bench = bench();
	bench.changed("plan.toml", "echo mode=plain >.env", "true");
	let walked = bench.walk("work", 0, &[]);
	assert_eq!(walked.code, Some(74_i32), "{walked:?}");
	assert!(walked.error.contains(".env"), "{walked:?}");
}
