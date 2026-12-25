use setting::{Check, Kind};

const CARGO_LANE: &str = "cargo";
pub(crate) const DOC: &str = "doc";
const COVERAGE: &str = "coverage";
const LINT: &str = "lint";

pub(crate) fn cargo_folder(check: &Check) -> Option<&'static str> {
	match &check.kind {
		Kind::Command(_) => match check.preset.as_deref() {
			Some("clippy") => Some(LINT),
			Some("doctest" | "rustdoc") => Some(DOC),
			_ => None,
		},
		Kind::Format(_) | Kind::Policy(_) => None,
		Kind::Test(rule) if rule.coverage.is_some() => Some(COVERAGE),
		Kind::Test(_) => Some("test"),
	}
}

pub(crate) fn donor_list(folder: &'static str) -> Vec<&'static str> {
	match folder {
		DOC => vec![DOC, LINT],
		LINT => vec![LINT, DOC],
		other => vec![other],
	}
}

pub(crate) fn is_cargo_lane(check: &Check) -> bool {
	cargo_folder(check).is_some() && check.lane.as_deref() == Some(CARGO_LANE)
}
