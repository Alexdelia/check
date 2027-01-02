use std::collections::BTreeMap;
use std::fs;
use std::iter::empty;
use std::path::{Component, Path};

use trace::{Access, TestCall, Trace};

use crate::remembered_choice::{
	ADDED_OPTION_VARIABLE, CONFIG_LIST, PYTEST_LIST, chosen, chosen_in_config, option_list,
	remembered_choice,
};
use crate::started_call::named_config_list;

const PYTEST_PACKAGE: &str = "_pytest";
const STEPWISE: &str = "--stepwise";
const STEPWISE_MEMORY: &str = "v/cache/stepwise";

pub(crate) fn traced_choice(trace: &Trace) -> Option<String> {
	let call_list = &trace.test_call_list;
	call_list
		.iter()
		.find_map(chosen_in_call)
		.or_else(|| {
			call_list
				.iter()
				.find_map(chosen_in_any_word)
				.filter(|_| has_read_pytest(trace))
		})
		.or_else(|| chosen_in_a_read_config(trace))
		.or_else(|| {
			read_iter(trace)
				.any(|path| path.ends_with(STEPWISE_MEMORY))
				.then(|| STEPWISE.to_owned())
		})
}

fn chosen_in_a_read_config(trace: &Trace) -> Option<String> {
	let named_list: Vec<&str> = trace.test_call_list.iter().flat_map(named_config).collect();
	read_iter(trace)
		.filter(|path| is_named(path, &CONFIG_LIST) || is_named(path, &named_list))
		.find_map(|path| chosen_in_config(&fs::read_to_string(path).ok()?))
		.filter(|_| has_read_pytest(trace))
}

fn chosen_in_any_word(call: &TestCall) -> Option<String> {
	call.word_list
		.iter()
		.chain(&call.added_option)
		.find_map(|word| chosen(word))
}

fn chosen_in_call(call: &TestCall) -> Option<String> {
	let variable_map: BTreeMap<String, String> = call
		.added_option
		.iter()
		.map(|added| (ADDED_OPTION_VARIABLE.to_owned(), added.clone()))
		.collect();
	remembered_choice(&call.word_list, &variable_map, empty())
}

fn has_read_pytest(trace: &Trace) -> bool {
	read_iter(trace).any(is_of_pytest)
}

fn is_named(path: &Path, name_list: &[&str]) -> bool {
	path.file_name()
		.is_some_and(|file| name_list.iter().any(|name| file == *name))
}

fn is_of_pytest(path: &Path) -> bool {
	is_named(path, &PYTEST_LIST)
		|| path
			.components()
			.any(|component| component == Component::Normal(PYTEST_PACKAGE.as_ref()))
}

fn named_config(call: &TestCall) -> Vec<&str> {
	let word_list: Vec<&str> = call
		.word_list
		.iter()
		.map(String::as_str)
		.chain(
			call.added_option
				.iter()
				.flat_map(|added| option_list(added)),
		)
		.collect();
	named_config_list(&word_list)
		.into_iter()
		.filter_map(|name| Path::new(name).file_name()?.to_str())
		.collect()
}

fn read_iter(trace: &Trace) -> impl Iterator<Item = &Path> {
	trace
		.access_map
		.iter()
		.filter(|(_, access)| **access == Access::Read)
		.map(|(path, _)| path.as_path())
}
