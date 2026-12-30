use toml::de::DeTable;

use crate::SettingError;
use crate::entry::Entry;
use crate::place::Place;
use crate::source::Source;

const NIX_HELP: &str = "nix flake update check";
const NUMBER_COUNT: usize = 3;
const OTHER_HELP: &str = "nix profile upgrade check";
const SAMPLE: &str = "a version such as '0.2.0'";
const SHELL_KEY: &str = "shell";
const SHELL_SWITCH: &str = "nix";
const SUFFIX_SIGN_LIST: [char; 2] = ['+', '-'];
const VERSION_KEY: &str = "minimum_version";

type Version = [u64; NUMBER_COUNT];

struct RequiredVersion<'text> {
	place: Place<'text>,
	text: String,
	version: Version,
}

impl<'text> RequiredVersion<'text> {
	fn of(
		source: &'text Source,
		table: &'text DeTable<'text>,
	) -> Result<Option<Self>, SettingError> {
		Entry::list_of(source, table)
			.into_iter()
			.find(|entry| entry.key == VERSION_KEY)
			.map(|entry| {
				if !entry.value.get_ref().is_str() {
					return Err(entry.expected(SAMPLE));
				}
				let text = entry.string()?;
				let version = version(&text).ok_or_else(|| {
					entry.error(format!("key '{VERSION_KEY}' holds '{text}', not {SAMPLE}"))
				})?;
				Ok(Self {
					place: entry.place(),
					text,
					version,
				})
			})
			.transpose()
	}
}

pub(crate) fn verify_version(
	main: (&Source, &DeTable<'_>),
	extended_list: &[Source],
	running: &str,
) -> Result<(), SettingError> {
	let has_key = |source: &&Source| source.text.contains(VERSION_KEY);
	let table_list: Vec<(&Source, DeTable<'_>)> = extended_list
		.iter()
		.filter(has_key)
		.filter_map(|source| Some((source, source.document().ok()?)))
		.collect();
	let mut required_list = Vec::new();
	required_list.extend(RequiredVersion::of(main.0, main.1)?);
	for (source, table) in &table_list {
		required_list.extend(RequiredVersion::of(source, table)?);
	}
	let known = version(without_suffix(running)).unwrap_or_default();
	required_list
		.into_iter()
		.filter(|required| required.version > known)
		.max_by_key(|required| required.version)
		.map_or(Ok(()), |required| {
			Err(required
				.place
				.error(format!(
					"check {needed} or newer is needed, {running} is running",
					needed = required.text
				))
				.with_help(if uses_nix(main.1) {
					NIX_HELP
				} else {
					OTHER_HELP
				}))
		})
}

fn uses_nix(table: &DeTable<'_>) -> bool {
	table
		.get(SHELL_KEY)
		.and_then(|shell| shell.get_ref().as_table())
		.and_then(|shell| shell.get(SHELL_SWITCH))
		.and_then(|switch| switch.get_ref().as_bool())
		.unwrap_or_default()
}

fn version(text: &str) -> Option<Version> {
	let part_list: Vec<&str> = text.split('.').collect();
	if part_list.len() > NUMBER_COUNT {
		return None;
	}
	let mut version = Version::default();
	for (number, part) in version.iter_mut().zip(part_list) {
		if !part.bytes().all(|byte| byte.is_ascii_digit()) {
			return None;
		}
		*number = part.parse().ok()?;
	}
	Some(version)
}

fn without_suffix(running: &str) -> &str {
	running.split(SUFFIX_SIGN_LIST).next().unwrap_or_default()
}
