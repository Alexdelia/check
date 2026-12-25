use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::ContentHash;
use setting::ROOT_PLACEHOLDER;

use crate::moved_value::MovedValue;
use crate::variable_layer::VariableLayer;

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

pub(crate) fn variable_part_map(
	layer: &VariableLayer,
	unset_list: &[&str],
) -> BTreeMap<String, String> {
	let mut part_map = layer.shell.part_map.clone();
	for name in unset_list {
		let _: &mut String = part_map
			.entry(part_name(OsStr::new(name)))
			.or_insert_with(|| UNSET.to_owned());
	}
	part_map.extend(
		MovedValue::new(&layer.keyed_map, &layer.root, Path::new(ROOT_PLACEHOLDER))
			.iter()
			.map(|(name, value)| (part_name(name), value_text(value))),
	);
	part_map.extend(
		layer
			.template_map
			.iter()
			.map(|(name, text)| (part_name(OsStr::new(name)), value_text(OsStr::new(text)))),
	);
	part_map
}
