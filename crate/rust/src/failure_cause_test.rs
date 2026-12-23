use std::fs;

use tempfile::TempDir;

use crate::failure_cause::{FailureCause, cause_list, failure_cause_map};

const REPORT: &str = r#"<testsuites name="nextest-run"><testsuite name="one">
<testcase name="t::good" classname="one" time="0.1"/>
<testcase name="t::flaky" classname="one"><flakyFailure type="test failure with exit code 101">x</flakyFailure></testcase>
<testcase name="t::bad" classname="one" time="0.1"><failure message="thread &apos;t&apos; panicked" type="test failure with exit code 101">text</failure>
<rerunFailure type="test timeout"/></testcase>
<testcase name="t::exit" classname="one"><failure type="test failure with exit code 3"/></testcase>
<testcase name="t::slow" classname="one"><failure type="test timeout"/></testcase>
<testcase name="t::abort" classname="two::run"><failure message="process aborted with signal 6 (SIGABRT) &lt;&amp;&quot;&gt;" type="test abort">x</failure></testcase>
<testcase name="t::quiet" classname="two::run"><failure type="test abort"/></testcase>
<testcase name="t::leak" classname="two::run"><error type="test exited with code 0, but leaked handles so was marked failed"/></testcase>
</testsuite></testsuites>"#;

fn other(text: &str) -> FailureCause {
	FailureCause::Other(text.to_owned())
}

#[test]
fn cause_of_each_failed_test_is_read() {
	let found: Vec<(String, FailureCause)> = cause_list(REPORT)
		.into_iter()
		.map(|((binary, test), cause)| (format!("{binary} {test}"), cause))
		.collect();
	assert_eq!(
		found,
		[
			("one t::bad".to_owned(), FailureCause::Exit),
			("one t::exit".to_owned(), other("failure with exit code 3")),
			("one t::slow".to_owned(), FailureCause::TimeOut),
			(
				"two::run t::abort".to_owned(),
				other("process aborted with signal 6 (SIGABRT) <&\">")
			),
			("two::run t::quiet".to_owned(), other("the process aborted")),
			(
				"two::run t::leak".to_owned(),
				other("exited with code 0, but leaked handles so was marked failed")
			),
		]
	);
}

#[test]
fn report_is_found_under_any_profile_and_name() {
	let store = TempDir::new().unwrap();
	assert!(failure_cause_map(store.path()).is_empty());
	fs::create_dir_all(store.path().join("coverage")).unwrap();
	fs::write(store.path().join("coverage/own.xml"), REPORT).unwrap();
	fs::write(
		store.path().join("coverage/other.txt"),
		REPORT.replace("t::", "x::"),
	)
	.unwrap();
	assert_eq!(failure_cause_map(store.path()).len(), 6);
	assert!(failure_cause_map(&store.path().join("missing")).is_empty());
}

#[test]
fn unnamed_or_unexplained_test_is_left_out() {
	for report in [
		"<testcase name=\"a\"><failure type=\"test timeout\"/></testcase>",
		"<testcase classname=\"one\"><failure type=\"test timeout\"/></testcase>",
		"<testcase classname=\"one\" name=\"a\"><failure message=\"x\"/></testcase>",
		"<testcase",
	] {
		assert_eq!(cause_list(report), []);
	}
}
