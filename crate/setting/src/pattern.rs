use globset::{Glob, GlobBuilder};

use crate::glob_alternative::alternative_list;
use crate::glob_scan::{GlobScan, standing_alone};

const EVERYTHING_INSIDE: &str = "/**";
const NEGATION: char = '!';
const RECURSIVE: &str = "**";

#[derive(Clone, Debug)]
pub(crate) struct Pattern {
	pub directory: Option<Glob>,
	pub letter_list: Vec<Glob>,
	pub negated: bool,
	pub path: Option<Glob>,
}

impl Pattern {
	pub(crate) fn parse(text: &str) -> Result<Vec<Self>, String> {
		let (negated, wanted) = text
			.strip_prefix(NEGATION)
			.map_or((false, text), |rest| (true, rest));
		every_alternative(wanted, negated).map_err(|cause| format!("pattern '{text}' {cause}"))
	}

	fn single(wanted: &str, anchored: bool, negated: bool) -> Result<Self, String> {
		let relative = relative(without_end(wanted))?;
		let inside = relative
			.strip_suffix(EVERYTHING_INSIDE)
			.filter(|directory| !directory.ends_with(RECURSIVE));
		let named = inside.unwrap_or(&relative);
		let glob_text = if anchored {
			named.to_owned()
		} else {
			format!("{RECURSIVE}/{named}")
		};
		let glob = compiled(&glob_text)?;
		let directory_only = wanted.ends_with('/') || inside.is_some();
		let covers_inside = directory_only || names_directory(&glob_text);
		if !GlobScan::of(&glob_text).matches_any_letter() {
			return Ok(Self {
				directory: covers_inside.then(|| glob.clone()),
				letter_list: Vec::new(),
				negated,
				path: (!directory_only).then_some(glob),
			});
		}
		let below = covers_inside
			.then(|| compiled(&format!("{glob_text}{EVERYTHING_INSIDE}")))
			.transpose()?;
		Ok(Self {
			directory: None,
			letter_list: (!directory_only)
				.then_some(glob)
				.into_iter()
				.chain(below)
				.collect(),
			negated,
			path: None,
		})
	}
}

pub(crate) fn is_negated(text: &str) -> bool {
	text.starts_with(NEGATION)
}

pub(crate) fn pattern_list(text_list: &[String]) -> Result<Vec<Pattern>, String> {
	text_list
		.iter()
		.map(|text| Pattern::parse(text))
		.collect::<Result<Vec<_>, _>>()
		.map(|alternative_list| alternative_list.concat())
}

fn compiled(text: &str) -> Result<Glob, String> {
	GlobBuilder::new(text)
		.backslash_escape(true)
		.empty_alternates(true)
		.literal_separator(true)
		.build()
		.map_err(|error| format!("is not valid: {cause}", cause = error.kind()))
}

fn every_alternative(wanted: &str, negated: bool) -> Result<Vec<Pattern>, String> {
	verify_class(wanted)?;
	let alternative_list = alternative_list(wanted)?;
	let anchored = alternative_list
		.iter()
		.any(|alternative| without_end(alternative).contains('/'));
	alternative_list
		.iter()
		.map(|alternative| Pattern::single(alternative, anchored, negated))
		.collect()
}

fn names_directory(glob: &str) -> bool {
	glob.rsplit('/')
		.next()
		.is_some_and(|name| !GlobScan::of(name).holds_wildcard())
}

fn relative(body: &str) -> Result<String, String> {
	let part_list: Vec<&str> = body
		.strip_prefix('/')
		.unwrap_or(body)
		.split('/')
		.filter(|&part| part != ".")
		.collect();
	if part_list.iter().all(|part| part.is_empty()) {
		return Err("names no file, write '**' for every file".to_owned());
	}
	if part_list.contains(&"") {
		return Err("holds an empty folder name".to_owned());
	}
	if part_list.contains(&"..") {
		return Err("leaves the repo, patterns are relative to its root".to_owned());
	}
	verify_recursive(&part_list)?;
	Ok(part_list.join("/"))
}

fn verify_class(wanted: &str) -> Result<(), String> {
	for class in GlobScan::of(wanted).class_list {
		if !class.is_ascii() {
			return Err(
				"holds a letter outside of ASCII between [ and ], write {a,b} instead".to_owned(),
			);
		}
		if class.contains('/') {
			return Err("holds '/' between [ and ], where it never matches".to_owned());
		}
	}
	Ok(())
}

fn verify_recursive(part_list: &[&str]) -> Result<(), String> {
	let right = part_list
		.iter()
		.map(|&part| standing_alone(part))
		.collect::<Vec<_>>()
		.join("/");
	if right == part_list.join("/") {
		return Ok(());
	}
	Err(format!(
		"holds '**' beside other text, where it would stop at '/', write '{right}'"
	))
}

fn without_end(wanted: &str) -> &str {
	wanted.strip_suffix('/').unwrap_or(wanted)
}

pub(crate) fn with_other_sign(text_list: &[String]) -> Vec<String> {
	text_list
		.iter()
		.map(|text| {
			text.strip_prefix(NEGATION)
				.map_or_else(|| format!("{NEGATION}{text}"), str::to_owned)
		})
		.collect()
}
