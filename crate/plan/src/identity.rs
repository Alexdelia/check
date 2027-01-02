use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use setting::{Check, FileRule, Kind};

use crate::basis::Basis;
use crate::check_survey::{CheckSurvey, INPUT, might_select};
use crate::entry_text::entry_text;
use crate::found_config::{FoundConfig, add_given_config};
use crate::git_history::read_history;
use crate::literal_input::literal_map;
use crate::named_part::NamedPart;
use crate::outside_package::add_outside_package;
use crate::part_draft::{FORMAT_VERSION, PartDraft, part_name};
use crate::path_text::path_text;

const ABSENT: &str = "absent";
const DEFINITION: &str = "definition";
const FILE: &str = "file";
const HISTORY: &str = "git history";
const LISTING: &str = "listing";
const LISTING_DOMAIN: &str = "check listing";
const VERSION: &str = "version";

#[derive(Debug)]
pub(crate) struct Identity<'plan> {
	pub draft: PartDraft,
	pub found: FoundConfig<'plan>,
	pub key: Key,
	pub listing: Option<FileRule>,
	pub named: NamedPart<'plan>,
	pub survey: &'plan CheckSurvey<'plan>,
}

impl<'plan> Identity<'plan> {
	pub(crate) const fn check(&self) -> &'plan Check {
		self.survey.check
	}

	pub(crate) fn enters(&self, path: &Path) -> bool {
		self.draft.path_set.contains(path)
			|| self
				.draft
				.folder_set
				.iter()
				.any(|folder| path.starts_with(folder))
			|| self.found.enters(path)
			|| self.named.enters(path)
			|| self.is_unit_input(path)
	}

	fn is_unit_input(&self, path: &Path) -> bool {
		self.survey.is_file_unit()
			&& self
				.survey
				.check
				.input
				.as_ref()
				.is_some_and(|rule| might_select(rule, path))
	}

	pub(crate) fn lists(&self, path: &Path) -> bool {
		self.listing
			.as_ref()
			.is_some_and(|rule| rule.selects_kept(path))
	}

	pub(crate) fn of(
		survey: &'plan CheckSurvey<'plan>,
		environment_map: &BTreeMap<String, String>,
		basis: &Basis,
	) -> io::Result<Self> {
		let mut draft = PartDraft::default();
		draft.part_map.extend(environment_map.clone());
		draft.add_hash(DEFINITION, &definition(survey));
		draft.add(VERSION, version(survey.check));
		let found = FoundConfig::new(survey);
		found.add_to(&mut draft)?;
		let given_set = add_given_config(&mut draft, survey)?;
		let named = NamedPart::of(&mut draft, survey, basis.variable_set(), given_set)?;
		if let Some(history) = read_history(survey, named.path_list())? {
			draft.reads_history = true;
			if !survey.check.recorded {
				draft.add(HISTORY, history);
			}
		}
		add_outside_package(&mut draft, survey)?;
		if survey.is_file_unit()
			&& let Some(rule) = &survey.check.input
		{
			add_input(&mut draft, survey, rule, &survey.literal_map);
		}
		add_written(&mut draft, survey, basis.own_change_set());
		let listing = listing_rule(survey)?;
		if let Some(rule) = &listing {
			draft.add(LISTING, listing_text(survey, rule));
		}
		if let Some(rule) = &survey.check.counted {
			add_input(&mut draft, survey, rule, &literal_map(rule, survey.survey)?);
		}
		Ok(Self {
			found,
			key: draft.key(),
			listing,
			named,
			survey,
			draft,
		})
	}
}

fn add_input(
	draft: &mut PartDraft,
	survey: &CheckSurvey<'_>,
	rule: &FileRule,
	literal_map: &BTreeMap<PathBuf, String>,
) {
	for position in survey.survey.input_list(rule) {
		if let Some(file) = survey.file(position) {
			let text = survey
				.link
				.text(position)
				.map_or_else(|| entry_text(file.entry), ToOwned::to_owned);
			draft.add(part_name(INPUT, file.path), text);
			let _: bool = draft.path_set.insert(file.path.to_path_buf());
			draft.folder_set.extend(survey.link.folder(position));
			survey
				.link
				.add_outside(position, file.path, &mut draft.outside);
			draft.leave_unkeyed(survey.link.unkeyed(position));
			draft
				.path_set
				.extend(survey.link.path_list(position).iter().cloned());
		}
	}
	for (path, text) in literal_map {
		let name = part_name(INPUT, path);
		draft.add(name.clone(), text.as_str());
		draft.outside.insert(name, false);
	}
}

fn add_written(draft: &mut PartDraft, survey: &CheckSurvey<'_>, path_set: &BTreeSet<PathBuf>) {
	for path in path_set {
		let name = part_name(FILE, path);
		let is_known = survey.reads(path)
			|| draft.path_set.contains(path)
			|| draft.ignored_set.contains(path)
			|| draft.part_map.contains_key(&name);
		if is_known {
			continue;
		}
		let text = survey
			.survey
			.position(path)
			.and_then(|position| survey.file(position))
			.map_or_else(|| ABSENT.to_owned(), |file| entry_text(file.entry));
		draft.add(name, text);
		let _: bool = draft.path_set.insert(path.clone());
	}
}

fn definition(survey: &CheckSurvey<'_>) -> String {
	let check = survey.check;
	if survey.is_file_unit() {
		format!(
			"{text}{definition}",
			definition = check.file_definition(),
			text = check.file.text
		)
	} else {
		check.judged_definition()
	}
}

fn listing_rule(survey: &CheckSurvey<'_>) -> io::Result<Option<FileRule>> {
	survey
		.tool
		.as_ref()
		.map(|tool| tool.listing)
		.filter(|pattern_list| !pattern_list.is_empty())
		.map(|pattern_list| {
			FileRule::new(pattern_list, &[])
				.map_err(|cause| io::Error::new(ErrorKind::InvalidInput, cause))
		})
		.transpose()
}

fn listing_text(survey: &CheckSurvey<'_>, rule: &FileRule) -> String {
	let mut encoder = KeyEncoder::new(LISTING_DOMAIN, FORMAT_VERSION);
	for file in &survey.survey.file_list {
		if rule.selects_kept(file.path) {
			encoder.push_text(&path_text(file.path));
		}
	}
	encoder.key().to_string()
}

fn version(check: &Check) -> String {
	match &check.kind {
		Kind::Policy(policy) => format!("policy {version}", version = policy.version()),
		Kind::Command(_) | Kind::Format(_) | Kind::Test(_) => env!("CARGO_PKG_VERSION").to_owned(),
	}
}
