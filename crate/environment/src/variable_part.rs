use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::ContentHash;
use setting::ROOT_PLACEHOLDER;

use crate::moved_value::MovedValue;
use crate::variable_layer::VariableLayer;
use crate::variable_name::HOME;

const PRIVATE: &str = "private";
const UNSET: &str = "unset";

pub(crate) fn part_name(name: &OsStr) -> String {
	name.to_str().map_or_else(
		|| format!("environment {text}", text = name.as_bytes().escape_ascii()),
		|text| format!("environment {text}"),
	)
}

pub(crate) fn value_text(value: &OsStr) -> String {
	ContentHash::of(value.as_bytes()).to_string()
}

fn valued(
	layer: &VariableLayer,
	given_map: &BTreeMap<OsString, OsString>,
) -> Vec<(String, String)> {
	MovedValue::new(given_map, &layer.root, Path::new(ROOT_PLACEHOLDER))
		.iter()
		.map(|(name, value)| (part_name(name), value_text(value)))
		.collect()
}

pub(crate) fn variable_part_map(
	layer: &VariableLayer,
	unset_list: &[&str],
) -> BTreeMap<String, String> {
	let mut part_map = layer.shell.part_map.clone();
	let unset = unset_list
		.iter()
		.map(|name| (part_name(OsStr::new(name)), UNSET.to_owned()));
	let private = [(part_name(OsStr::new(HOME)), PRIVATE.to_owned())];
	for (name, text) in valued(layer, &layer.user_map)
		.into_iter()
		.chain(unset)
		.chain(private)
	{
		let _: &mut String = part_map.entry(name).or_insert(text);
	}
	part_map.extend(valued(layer, &layer.keyed_map));
	part_map.extend(valued(layer, &layer.found_map));
	part_map.extend(
		layer
			.template_map
			.iter()
			.map(|(name, text)| (part_name(OsStr::new(name)), value_text(OsStr::new(text)))),
	);
	part_map
}
