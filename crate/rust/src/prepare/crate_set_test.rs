use std::ffi::OsString;
use std::path::Path;

use capture::{Call, StepEnd};
use futures::FutureExt as _;

use crate::test_support::{AnswerStep, ran, ran_with};
use crate::{CrateRequest, CrateSetEnd, prepared_crate_set};

const ABSENT: &str = "error: failed to download `itoa v1.0.0`\n\nCaused by:\n  attempting to make an HTTP request, but --offline was specified\n";
fn request() -> CrateRequest<'static> {
	CrateRequest {
		caller_list: &[],
		directory: Path::new("/work"),
		env_list: &[],
		is_all_feature: false,
		is_locked: true,
		is_offline: false,
		target_list: &[],
	}
}

fn has(call: &Call, flag: &str) -> bool {
	call.argv().iter().any(|argument| *argument == flag)
}

fn ended(
	request: &CrateRequest<'_>,
	cargo: impl Fn(&Call) -> StepEnd,
) -> (CrateSetEnd, Vec<Vec<String>>) {
	let step = AnswerStep::new(|label, call| {
		if label == "host" {
			ran("rustc 1.90.0\nhost: here\n")
		} else {
			cargo(call)
		}
	});
	let end = prepared_crate_set(request, &step).now_or_never().unwrap();
	let call_list = step.argument_list();
	(end, call_list)
}

#[test]
fn nothing_is_asked_of_the_network_when_everything_is_here() {
	let (end, call_list) = ended(&request(), |_| ran("{}"));

	assert_eq!(end, CrateSetEnd::Ready);
	assert_eq!(
		call_list[1].join(" "),
		"cargo metadata --format-version 1 --filter-platform here --locked --offline"
	);
	assert_eq!(call_list.len(), 2);
}

#[test]
fn absent_crate_is_fetched_with_the_environment_of_the_caller() {
	let caller_list: [(OsString, OsString); 1] = [("HTTPS_PROXY".into(), "near".into())];
	let wanted = CrateRequest {
		caller_list: &caller_list,
		..request()
	};
	let step = AnswerStep::new(|label, call| match label {
		"host" => ran("host: here"),
		_ if has(call, "--offline") => ran_with(101, "", ABSENT),
		_ => ran("{}"),
	});

	assert_eq!(
		prepared_crate_set(&wanted, &step).now_or_never().unwrap(),
		CrateSetEnd::Ready
	);
	assert_eq!(step.env(1, "HTTPS_PROXY"), None);
	assert_eq!(step.env(2, "HTTPS_PROXY").as_deref(), Some("near"));
}

#[test]
fn network_is_left_alone_on_request() {
	let wanted = CrateRequest {
		is_offline: true,
		..request()
	};
	let (end, call_list) = ended(&wanted, |_| ran_with(101, "", ABSENT));

	assert_eq!(end, CrateSetEnd::Unavailable("not all are here".to_owned()));
	assert_eq!(call_list.len(), 2);
}

#[test]
fn old_lock_file_is_known_from_the_call_with_network_only() {
	let (end, call_list) = ended(&request(), |call| {
		if has(call, "--offline") {
			ran_with(101, "", "error: no matching package named `ryu` found")
		} else {
			ran_with(
				101,
				"",
				"error: cannot update the lock file /work/Cargo.lock because --locked was passed",
			)
		}
	});

	assert_eq!(end, CrateSetEnd::Behind);
	assert_eq!(call_list.len(), 3);
}

#[test]
fn crate_only_a_feature_needs_may_be_absent() {
	let wanted = CrateRequest {
		is_all_feature: true,
		..request()
	};
	let (end, _) = ended(&wanted, |call| {
		if has(call, "--all-features") {
			ran_with(101, "", ABSENT)
		} else {
			ran("{}")
		}
	});

	assert_eq!(end, CrateSetEnd::Ready);
}

#[test]
fn mistake_of_the_project_is_left_to_the_checks() {
	let (end, _) = ended(&request(), |_| {
		ran_with(
			101,
			"",
			"error: failed to parse manifest at `/work/Cargo.toml`",
		)
	});

	assert_eq!(end, CrateSetEnd::Unread);
}
