use setting::{Check, Kind};

const CARGO_LANE: &str = "cargo";
const COVERAGE: &str = "coverage";
const DOCUMENT_LIST: [&str; 2] = ["doctest", "rustdoc"];
const DOCTEST: &str = "doctest";
const LINT: &str = "lint";
const TEST: &str = "test";

pub(crate) fn cargo_folder(check: &Check) -> Option<&'static str> {
	match &check.kind {
		Kind::Command(_) if !check.is_cargo_build() => None,
		Kind::Command(_) if check.preset.as_deref() == Some(DOCTEST) => Some(TEST),
		Kind::Command(_) => Some(LINT),
		Kind::Format(_) | Kind::Policy(_) => None,
		Kind::Test(rule) if rule.coverage.is_some() => Some(COVERAGE),
		Kind::Test(_) => Some(TEST),
	}
}

pub(crate) fn is_cargo_lane(check: &Check) -> bool {
	cargo_folder(check).is_some() && check.lane.as_deref() == Some(CARGO_LANE)
}

pub(crate) fn is_documented(check: &Check) -> bool {
	check
		.preset
		.as_deref()
		.is_some_and(|preset| DOCUMENT_LIST.contains(&preset))
}
