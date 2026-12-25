use std::collections::BTreeSet;

use capture::{Call, Capture as _};

use crate::git_env::{LOCAL_ENV_LIST, NO_REPLACEMENT, STEADY_CONFIG_LIST, scrubbed, with_config};
use crate::test_support::Repository;

#[test]
fn removed_names_are_the_ones_of_real_git() {
	let repository = Repository::new();
	let answer = repository.answer(&["rev-parse", "--local-env-vars"]);
	let expected: BTreeSet<&str> = answer.lines().collect();
	assert_eq!(BTreeSet::from(LOCAL_ENV_LIST), expected);
}

#[test]
fn scrubbed_call_removes_every_name_and_stays_quiet() {
	let call = scrubbed(Call::new("git", "/"));
	let value_of = |name: &str| {
		call.env_list()
			.iter()
			.rev()
			.find(|setting| setting.name == name)
			.map(|setting| setting.value.clone())
	};
	for name in LOCAL_ENV_LIST
		.into_iter()
		.filter(|name| *name != NO_REPLACEMENT)
		.chain(["GIT_LITERAL_PATHSPECS"])
	{
		assert_eq!(value_of(name), Some(None), "{name}");
	}
	assert_eq!(value_of(NO_REPLACEMENT), Some(Some("1".into())));
	assert_eq!(value_of("GIT_OPTIONAL_LOCKS"), Some(Some("0".into())));
	assert_eq!(value_of("LC_ALL"), Some(Some("C".into())));
}

#[test]
fn steady_configuration_wins_over_the_one_of_the_repository() {
	let repository = Repository::new();
	for key in ["core.checkStat", "core.fsmonitor", "core.trustctime"] {
		repository.run(&["config", key, "minimal"]);
	}
	for (key, value) in STEADY_CONFIG_LIST {
		let call = Call::new("git", repository.root()).argument_list(["config", "--get", key]);
		let answer = repository
			.capture()
			.run(&with_config(call, &STEADY_CONFIG_LIST));
		assert_eq!(answer.unwrap().text(), value);
	}
}
