use crate::test_event::{TestGroup, TestLog};

const SUITE: &str = r#"{"type":"suite","event":"started","test_count":3,"nextest":{"crate":"one","test_binary":"one","kind":"lib"}}"#;

fn log(line_list: &[&str]) -> TestLog {
	TestLog::read(line_list.join("\n").as_bytes())
}

#[test]
fn each_end_is_counted_and_a_failure_is_kept_whole() {
	let read = log(&[
		"noise",
		SUITE,
		r#"{"type":"test","event":"started","name":"one::one$t::a"}"#,
		r#"{"type":"test","event":"ok","name":"one::one$t::a#2","exec_time":0.01}"#,
		r#"{"type":"test","event":"failed","name":"one::one$t::c#3","exec_time":1.5,"stdout":"out","reason":"why"}"#,
		r#"{"type":"suite","event":"failed","passed":1,"failed":1,"ignored":1,"nextest":{"crate":"one","test_binary":"one","kind":"lib"}}"#,
		SUITE,
	]);
	let group = read.group("one::one").unwrap();
	assert_eq!((group.passed, group.ignored(), group.failed()), (1, 1, 1));
	assert_eq!((group.ended(), group.expected()), (3, 3));
	assert!(group.is_complete());
	assert!(!group.passed_whole());
	let failure = &group.failure_list[0];
	assert_eq!(failure.name, "t::c");
	assert_eq!(failure.output, "out");
	assert_eq!(failure.reason.as_deref(), Some("why"));
	assert!((failure.second - 1.5).abs() < f64::EPSILON);
	assert_eq!(read.sum(TestGroup::ended), 3);
	assert_eq!(read.group("two::two"), None);
}

#[test]
fn group_with_a_missing_test_has_not_passed() {
	let read = log(&[
		SUITE,
		r#"{"type":"test","event":"ok","name":"one::one$t::a"}"#,
	]);
	assert!(!read.group("one::one").unwrap().passed_whole());
}

#[test]
fn library_and_program_of_1_name_are_judged_together() {
	let program = SUITE
		.replace("\"lib\"", "\"bin\"")
		.replace("\"test_count\":3", "\"test_count\":1");
	let test =
		|event: &str| format!(r#"{{"type":"test","event":"{event}","name":"one::one$t::a"}}"#);
	let ended = [test("ok"), test("ok"), test("ok")].join("\n");
	assert!(
		!log(&[SUITE, &program, &ended])
			.group("one::one")
			.unwrap()
			.passed_whole()
	);
	let program_end = program
		.replace("started", "ok")
		.replace("\"test_count\":1", "\"ignored\":1");
	assert!(
		log(&[SUITE, &program, &ended, &program_end])
			.group("one::one")
			.unwrap()
			.passed_whole()
	);
}

#[test]
fn report_of_real_nextest_with_ignored_tests_is_whole() {
	let read = log(&[
		r#"{"type":"suite","event":"started","test_count":2,"nextest":{"crate":"one","test_binary":"one","kind":"lib"}}"#,
		r#"{"type":"test","event":"started","name":"one::one$waits"}"#,
		r#"{"type":"suite","event":"ok","passed":0,"failed":0,"ignored":1,"measured":0,"filtered_out":1,"exec_time":0,"nextest":{"crate":"one","test_binary":"one","kind":"lib"}}"#,
		r#"{"type":"suite","event":"started","test_count":1,"nextest":{"crate":"two","test_binary":"two","kind":"lib"}}"#,
		r#"{"type":"test","event":"started","name":"two::two$waits"}"#,
		r#"{"type":"suite","event":"started","test_count":2,"nextest":{"crate":"one","test_binary":"one","kind":"lib"}}"#,
		r#"{"type":"test","event":"started","name":"one::one$passes"}"#,
		r#"{"type":"test","event":"ok","name":"one::one$passes","exec_time":0.004642855}"#,
		r#"{"type":"suite","event":"ok","passed":1,"failed":0,"ignored":1,"measured":0,"filtered_out":1,"exec_time":0.004642855,"nextest":{"crate":"one","test_binary":"one","kind":"lib"}}"#,
		r#"{"type":"suite","event":"ok","passed":0,"failed":0,"ignored":1,"measured":0,"filtered_out":18446744073709551615,"exec_time":0,"nextest":{"crate":"two","test_binary":"two","kind":"lib"}}"#,
	]);
	assert!(read.group_list().all(|(_, group)| group.passed_whole()));
	assert_eq!(
		(
			read.sum(TestGroup::expected),
			read.sum(TestGroup::ignored),
			read.sum(TestGroup::ran)
		),
		(3, 2, 1)
	);
}

#[test]
fn name_with_a_number_sign_that_is_no_retry_is_kept() {
	let read = log(&[r#"{"type":"test","event":"failed","name":"one::one$case#a"}"#]);
	assert_eq!(
		read.group("one::one").unwrap().failure_list[0].name,
		"case#a"
	);
}

#[test]
fn unknown_events_change_nothing() {
	assert_eq!(
		log(&[
			r#"{"type":"bench","event":"ok","name":"one::one$a"}"#,
			r#"{"type":"test","event":"ok"}"#,
			r#"{"type":"suite","event":"started"}"#,
		]),
		TestLog::default()
	);
}
