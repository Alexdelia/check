use std::collections::BTreeMap;

use std::time::Duration;

use serde::Deserialize;

use crate::EndedTest;

const NAME_SEPARATOR: char = '$';
const RETRY_SEPARATOR: char = '#';

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TestLog {
	group_map: BTreeMap<String, TestGroup>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TestGroup {
	pub expected_map: BTreeMap<String, u64>,
	pub failure_list: Vec<FailedTest>,
	pub ignored_map: BTreeMap<String, u64>,
	pub passed: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FailedTest {
	pub name: String,
	pub output: String,
	pub reason: Option<String>,
	pub second: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LineEnd {
	Suite(String),
	Test(EndedTest),
}

#[derive(Debug, Deserialize)]
struct Event {
	#[serde(rename = "event")]
	action: String,
	#[serde(default)]
	exec_time: f64,
	#[serde(default)]
	ignored: u64,
	name: Option<String>,
	nextest: Option<EventSuite>,
	reason: Option<String>,
	#[serde(default)]
	stdout: String,
	#[serde(default)]
	test_count: u64,
	#[serde(rename = "type")]
	topic: String,
}

#[derive(Debug, Deserialize)]
struct EventSuite {
	kind: String,
	#[serde(rename = "crate")]
	package: String,
	test_binary: String,
}

impl TestGroup {
	pub(crate) fn ended(&self) -> u64 {
		self.ran().saturating_add(self.ignored())
	}

	pub(crate) fn expected(&self) -> u64 {
		self.expected_map.values().sum()
	}

	pub(crate) fn failed(&self) -> u64 {
		u64::try_from(self.failure_list.len()).unwrap_or(u64::MAX)
	}

	pub(crate) fn ignored(&self) -> u64 {
		self.ignored_map.values().sum()
	}

	pub(crate) fn is_complete(&self) -> bool {
		self.ended() == self.expected()
	}

	pub(crate) fn kept(&self) -> u64 {
		if self.passed_whole() { self.ran() } else { 0 }
	}

	pub(crate) fn passed_whole(&self) -> bool {
		self.is_complete() && self.failure_list.is_empty()
	}

	pub(crate) fn ran(&self) -> u64 {
		self.failed().saturating_add(self.passed)
	}
}

impl TestLog {
	pub(crate) fn add_line(&mut self, line: &str) -> Option<LineEnd> {
		let event: Event = serde_json::from_str(line).ok()?;
		match event.topic.as_str() {
			"suite" => self.add_suite(event).map(LineEnd::Suite),
			"test" => self.add_test(event).map(LineEnd::Test),
			_ => None,
		}
	}

	fn add_suite(&mut self, event: Event) -> Option<String> {
		let suite = event.nextest?;
		let name = format!(
			"{package}::{name}",
			package = suite.package,
			name = suite.test_binary
		);
		let group = self.group_map.entry(name.clone()).or_default();
		if event.action == "started" {
			let _: Option<u64> = group.expected_map.insert(suite.kind, event.test_count);
			return None;
		}
		let _: Option<u64> = group.ignored_map.insert(suite.kind, event.ignored);
		Some(name)
	}

	fn add_test(&mut self, event: Event) -> Option<EndedTest> {
		let (group_name, test) = event.name.as_deref()?.split_once(NAME_SEPARATOR)?;
		if matches!(event.action.as_str(), "ignored" | "started") {
			return None;
		}
		let name = without_retry(test);
		let ended = EndedTest {
			duration: Duration::try_from_secs_f64(event.exec_time).unwrap_or_default(),
			has_failed: event.action != "ok",
			is_retried: name != test,
			name: format!("{group_name} {name}"),
		};
		let group = self.group_map.entry(group_name.to_owned()).or_default();
		match event.action.as_str() {
			"ok" => group.passed = group.passed.saturating_add(1),
			_ => group.failure_list.push(FailedTest {
				name: name.to_owned(),
				output: event.stdout,
				reason: event.reason,
				second: event.exec_time,
			}),
		}
		Some(ended)
	}

	pub(crate) fn group(&self, name: &str) -> Option<&TestGroup> {
		self.group_map.get(name)
	}

	pub(crate) fn group_list(&self) -> impl Iterator<Item = (&String, &TestGroup)> {
		self.group_map.iter()
	}

	pub(crate) fn read(stdout: &[u8]) -> Self {
		let mut log = Self::default();
		for line in String::from_utf8_lossy(stdout).lines() {
			drop(log.add_line(line));
		}
		log
	}

	pub(crate) fn sum(&self, count: fn(&TestGroup) -> u64) -> u64 {
		self.group_map.values().map(count).sum()
	}
}

fn without_retry(name: &str) -> &str {
	match name.rsplit_once(RETRY_SEPARATOR) {
		Some((test, attempt))
			if !attempt.is_empty() && attempt.bytes().all(|byte| byte.is_ascii_digit()) =>
		{
			test
		}
		_ => name,
	}
}
