use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::iter::empty;
use std::path::{Component, Path};

use trace::{Access, TestCall, Trace};

use crate::argument_file::with_argument_file;
use crate::remembered_choice::{
	ADDED_OPTION_VARIABLE, CONFIG_LIST, PYTEST_LIST, chosen_in_config, option_list,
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
		.find_map(|call| chosen_in_call(trace, call))
		.or_else(|| chosen_in_a_read_config(trace))
		.or_else(|| {
			read_iter(trace)
				.any(|path| path.ends_with(STEPWISE_MEMORY))
				.then(|| STEPWISE.to_owned())
		})
}

fn argument_file(trace: &Trace, name: &str) -> Option<String> {
	let file = Path::new(name).file_name()?;
	let text_list: Vec<String> = read_iter(trace)
		.filter(|path| path.file_name() == Some(file))
		.filter_map(|path| fs::read_to_string(path).ok())
		.collect();
	(!text_list.is_empty()).then(|| text_list.join("\n"))
}

fn chosen_in_a_read_config(trace: &Trace) -> Option<String> {
	let named_list: Vec<String> = trace
		.test_call_list
		.iter()
		.flat_map(|call| named_config(trace, call))
		.collect();
	read_iter(trace)
		.filter(|path| is_named(path, &CONFIG_LIST) || is_named(path, &named_list))
		.find_map(|path| {
			chosen_in_config(&fs::read_to_string(path).ok()?, &|name| {
				argument_file(trace, name)
			})
		})
		.filter(|_| read_iter(trace).any(is_of_pytest))
}

fn chosen_in_call(trace: &Trace, call: &TestCall) -> Option<String> {
	let variable_map: BTreeMap<String, String> = call
		.added_option
		.iter()
		.map(|added| (ADDED_OPTION_VARIABLE.to_owned(), added.clone()))
		.collect();
	remembered_choice(&call.word_list, &variable_map, empty(), &|name| {
		argument_file(trace, name)
	})
}

fn is_named(path: &Path, name_list: &[impl AsRef<OsStr>]) -> bool {
	path.file_name()
		.is_some_and(|file| name_list.iter().any(|name| file == name.as_ref()))
}

fn is_of_pytest(path: &Path) -> bool {
	is_named(path, &PYTEST_LIST)
		|| path
			.components()
			.any(|component| component == Component::Normal(PYTEST_PACKAGE.as_ref()))
}

fn named_config(trace: &Trace, call: &TestCall) -> Vec<String> {
	let text_list: Vec<String> = call
		.word_list
		.iter()
		.chain(&call.added_option)
		.flat_map(|text| with_argument_file(text, &|name| argument_file(trace, name)))
		.collect();
	let word_list: Vec<&str> = text_list
		.iter()
		.flat_map(|text| option_list(text))
		.collect();
	named_config_list(&word_list)
		.into_iter()
		.filter_map(|name| Some(Path::new(name).file_name()?.to_str()?.to_owned()))
		.collect()
}

fn read_iter(trace: &Trace) -> impl Iterator<Item = &Path> {
	trace
		.access_map
		.iter()
		.filter(|(_, access)| **access == Access::Read)
		.map(|(path, _)| path.as_path())
}
