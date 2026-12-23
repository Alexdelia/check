use std::collections::BTreeMap;

use serde::Deserialize;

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
	pub ignored: u64,
	pub passed: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FailedTest {
	pub name: String,
	pub output: String,
	pub reason: Option<String>,
	pub second: f64,
}

#[derive(Debug, Deserialize)]
struct Event {
	#[serde(rename = "event")]
	action: String,
	#[serde(default)]
	exec_time: f64,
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
		self.failed()
			.saturating_add(self.ignored)
			.saturating_add(self.passed)
	}

	pub(crate) fn expected(&self) -> u64 {
		self.expected_map.values().sum()
	}

	pub(crate) fn failed(&self) -> u64 {
		u64::try_from(self.failure_list.len()).unwrap_or(u64::MAX)
	}

	pub(crate) fn is_complete(&self) -> bool {
		self.ended() == self.expected()
	}

	pub(crate) fn passed_whole(&self) -> bool {
		self.is_complete() && self.failure_list.is_empty()
	}
}

impl TestLog {
	pub(crate) fn add_line(&mut self, line: &str) {
		let Ok(event) = serde_json::from_str::<Event>(line) else {
			return;
		};
		match event.topic.as_str() {
			"suite" => self.add_suite(event),
			"test" => self.add_test(event),
			_ => {}
		}
	}

	fn add_suite(&mut self, event: Event) {
		if let Some(suite) = event.nextest.filter(|_| event.action == "started") {
			let group = format!(
				"{package}::{name}",
				package = suite.package,
				name = suite.test_binary
			);
			let _: Option<u64> = self
				.group_map
				.entry(group)
				.or_default()
				.expected_map
				.insert(suite.kind, event.test_count);
		}
	}

	fn add_test(&mut self, event: Event) {
		let Some((group_name, test)) = event
			.name
			.as_deref()
			.and_then(|name| name.split_once(NAME_SEPARATOR))
		else {
			return;
		};
		if event.action == "started" {
			return;
		}
		let group = self.group_map.entry(group_name.to_owned()).or_default();
		match event.action.as_str() {
			"ok" => group.passed = group.passed.saturating_add(1),
			"ignored" => group.ignored = group.ignored.saturating_add(1),
			_ => group.failure_list.push(FailedTest {
				name: without_retry(test).to_owned(),
				output: event.stdout,
				reason: event.reason,
				second: event.exec_time,
			}),
		}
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
			log.add_line(line);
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
