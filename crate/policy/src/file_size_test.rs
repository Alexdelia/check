use crate::Policy;
use crate::test_support::{assert_accepted, assert_refused, report};

const LIMIT: Policy = Policy::FileSize { limit: 300 };

fn line_list(count: usize) -> String {
	"x\n".repeat(count)
}

#[test]
fn file_size_refuses_a_file_over_the_limit() {
	for path in [
		"a_test.rs",
		"a.test.ts",
		"a.test.tsx",
		"a_test.py",
		"script/a_test.bash",
		"crate/x/tests/a.rs",
		"a.rs",
		"c d.rs",
		"-n.rs",
		"notes.txt",
		"Cargo.lock.bak",
		"MYLICENSE",
		"LICENSE.md",
		"a.lock",
		"uv.lock",
		"bun.lock",
	] {
		assert_eq!(
			report(&LIMIT, path, line_list(301)),
			["301: 301 lines, limit 300"],
			"{path}"
		);
		assert_accepted(&LIMIT, path, &[line_list(300)]);
	}
}

#[test]
fn file_size_exempts_generated_and_legal_files_at_any_depth() {
	for path in [
		"Cargo.lock",
		"nested/flake.lock",
		"LICENSE",
		"nested/LICENSE",
	] {
		assert_accepted(&LIMIT, path, &[line_list(301)]);
	}
}

#[test]
fn file_size_counts_blank_and_unterminated_lines() {
	let blank_line_list = [line_list(290), "\n".repeat(10)].concat();
	assert_accepted(&LIMIT, "a.rs", &[blank_line_list.clone(), String::new()]);
	assert_refused(&LIMIT, "a.rs", &[format!("{blank_line_list}\n")]);
	let unterminated = |count| [line_list(count), "x".to_owned()].concat();
	assert_accepted(&LIMIT, "a.md", &[unterminated(299)]);
	assert_eq!(
		report(&LIMIT, "a.md", unterminated(300)),
		["301: 301 lines, limit 300"]
	);
}

#[test]
fn file_size_counts_past_one_chunk_of_blank_lines() {
	assert_eq!(
		report(&LIMIT, "a.rs", "\n".repeat(1000)),
		["301: 1000 lines, limit 300"]
	);
}
