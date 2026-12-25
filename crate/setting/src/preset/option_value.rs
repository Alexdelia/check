use std::ops::RangeInclusive;

use toml::Value;

use crate::PresetInput;
use crate::preset::byte_size::byte_size;

const PERCENTAGE: RangeInclusive<f64> = 0.0_f64..=100.0_f64;

pub(super) fn byte_limit(input: &PresetInput<'_>, name: &str) -> Result<Option<u64>, String> {
	option(input, name, "a size such as 500000 or \"1MB\"", |value| {
		value.as_str().map_or_else(
			|| {
				value
					.as_integer()
					.and_then(|given| u64::try_from(given).ok())
					.filter(|&given| given > 0)
			},
			byte_size,
		)
	})
}

pub(super) fn choice(
	input: &PresetInput<'_>,
	name: &str,
	allowed: &[&str],
) -> Result<Option<String>, String> {
	let expected = format!(
		"one of {list}",
		list = allowed
			.iter()
			.map(|word| format!("\"{word}\""))
			.collect::<Vec<_>>()
			.join(", ")
	);
	option(input, name, &expected, |value| {
		value
			.as_str()
			.filter(|text| allowed.contains(text))
			.map(str::to_owned)
	})
}

pub(super) fn count(input: &PresetInput<'_>, name: &str) -> Result<Option<usize>, String> {
	option(input, name, "an integer over 0", |value| {
		value
			.as_integer()
			.and_then(|given| usize::try_from(given).ok())
			.filter(|&given| given > 0)
	})
}

pub(super) fn flag(input: &PresetInput<'_>, name: &str) -> Result<Option<bool>, String> {
	option(input, name, "true or false", Value::as_bool)
}

fn option<T, F>(
	input: &PresetInput<'_>,
	name: &str,
	expected: &str,
	convert: F,
) -> Result<Option<T>, String>
where
	F: FnOnce(&Value) -> Option<T>,
{
	input
		.option_map
		.get(name)
		.map(|value| {
			convert(value).ok_or_else(|| format!("key '{name}' must be {expected}, not {value}"))
		})
		.transpose()
}

pub(super) fn percentage(input: &PresetInput<'_>, name: &str) -> Result<Option<f64>, String> {
	option(input, name, "a number from 0 to 100", |value| {
		value
			.as_float()
			.or_else(|| {
				value
					.as_integer()
					.and_then(|given| i32::try_from(given).ok())
					.map(f64::from)
			})
			.filter(|given| PERCENTAGE.contains(given))
	})
}

pub(super) fn required<T>(found: Option<T>, name: &str, expected: &str) -> Result<T, String> {
	found.ok_or_else(|| format!("key '{name}' is required: {expected}"))
}

pub(super) fn text(input: &PresetInput<'_>, name: &str) -> Result<Option<String>, String> {
	option(input, name, "a string that is not empty", |value| {
		value
			.as_str()
			.filter(|given| !given.is_empty())
			.map(str::to_owned)
	})
}

pub(super) fn text_list(
	input: &PresetInput<'_>,
	name: &str,
) -> Result<Option<Vec<String>>, String> {
	option(input, name, "a list of strings, not empty", |value| {
		value
			.as_array()
			.filter(|list| !list.is_empty())?
			.iter()
			.map(|item| {
				item.as_str()
					.filter(|given| !given.is_empty())
					.map(str::to_owned)
			})
			.collect()
	})
}
