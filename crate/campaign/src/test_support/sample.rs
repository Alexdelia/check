use std::path::Path;

use crate::answer::{AnsweredCheck, Status};
use crate::plain_verdict::PlainVerdict;
use crate::plan::Plan;
use crate::truth::PlainEnd;

pub(crate) fn answered(status: Status, failed: &[&str]) -> AnsweredCheck {
	AnsweredCheck {
		cached: false,
		failed: failed.iter().map(ToString::to_string).collect(),
		finding_text: String::new(),
		log_only: Vec::new(),
		log_text: String::new(),
		message: None,
		name: "suite".to_owned(),
		reason: None,
		run: 1,
		status,
		test_run: None,
		total: 1,
	}
}

pub(crate) fn failed_end(failed: &[&str]) -> PlainEnd {
	PlainEnd {
		failed: failed.iter().map(ToString::to_string).collect(),
		verdict: PlainVerdict::Failed,
		..passed_end()
	}
}

pub(crate) fn passed_end() -> PlainEnd {
	PlainEnd {
		cpu_ms: 0,
		failed: Vec::new(),
		raw: String::new(),
		test_count: Some(3),
		unread_count: 0,
		verdict: PlainVerdict::Passed,
		wall_ms: 0,
	}
}

pub(crate) fn plan(reader: &str) -> Plan {
	let text = format!(
		"folder = \"a\"\nimage = \"none\"\nsource = [\"*\"]\n[check.suite]\ncommand = [\"true\"]\nreader = \"{reader}\"\n"
	);
	Plan::parsed(&text, Path::new("plan.toml")).expect("not a plan")
}
