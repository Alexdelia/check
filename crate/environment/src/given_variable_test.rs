use std::collections::BTreeMap;
use std::ffi::OsString;

use crate::{Caller, given_variable_list};

#[test]
fn only_what_is_named_or_of_the_tool_is_given() {
	let name_list = [
		"CHECK_SHELL",
		"GIT_DIR",
		"MISE_ENV",
		"PATH",
		"SECRET_TOKEN",
		"TEAM_ONE",
	];
	let caller = Caller {
		variable_map: name_list
			.map(|name| (OsString::from(name), OsString::from("x")))
			.into_iter()
			.collect::<BTreeMap<_, _>>(),
		..Caller::default()
	};
	let given = |pattern: &str| {
		given_variable_list(&caller, &[pattern.to_owned()], &|name| name == "MISE_ENV")
			.into_iter()
			.map(|(name, _)| name.into_string().unwrap())
			.collect::<Vec<_>>()
	};

	assert_eq!(given("TEAM_*"), ["MISE_ENV", "TEAM_ONE"]);
	assert_eq!(given("*"), ["MISE_ENV", "SECRET_TOKEN", "TEAM_ONE"]);
}
