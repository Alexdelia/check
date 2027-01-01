use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::guess::guess_result::Guess;
use crate::guess::line_message::is_telling;
use crate::guess::resolver::Known;
use crate::report::Report;
use crate::{Finding, LeftOut, Severity, byte_text};

const DETAIL_LIMIT: usize = 6;
const FINDING_LIMIT: usize = 1000;
const LOOK_LIMIT: usize = 100;

#[derive(Debug, Default)]
pub(crate) struct Collection {
	aside_list: Vec<Finding>,
	finding_list: Vec<Finding>,
	is_partial: bool,
	left_out: LeftOut,
	path_map: HashMap<PathBuf, Vec<usize>>,
	path_set: HashSet<PathBuf>,
	place_map: HashMap<(PathBuf, Option<u32>), Vec<usize>>,
	sequel_list: Vec<Finding>,
	sure_set: HashSet<PathBuf>,
}

impl Collection {
	pub(crate) fn add(&mut self, known: Known<'_>, finding: Finding) {
		let path = byte_text::path(known.path);
		if known.is_sure {
			let _: bool = self.sure_set.insert(path.clone());
		}
		let _: bool = self.path_set.insert(path.clone());
		self.is_partial |= finding.message.trim().is_empty();
		let place = (path.clone(), finding.line);
		let same = self
			.place_map
			.get(&place)
			.into_iter()
			.flatten()
			.find(|position| {
				self.finding_list
					.get(**position)
					.is_some_and(|other| is_same_column(other.column, finding.column))
			})
			.copied();
		if let Some(first) = same.and_then(|position| self.finding_list.get_mut(position)) {
			if !merge(first, &finding) {
				self.leave_out();
			}
		} else if self.is_full() {
			self.leave_out();
		} else {
			self.path_map
				.entry(path.clone())
				.or_default()
				.push(self.finding_list.len());
			self.place_map
				.entry(place)
				.or_default()
				.push(self.finding_list.len());
			self.finding_list.push(finding.at(path));
		}
	}

	pub(crate) fn add_aside(&mut self, known: Known<'_>, finding: Finding) {
		if self.aside_list.len() < FINDING_LIMIT {
			self.aside_list
				.push(finding.at(byte_text::path(known.path)));
		}
	}

	pub(crate) fn add_note(&mut self, note: &Finding) -> bool {
		let Some(last) = self.finding_list.last_mut() else {
			return false;
		};
		let text = format!(
			"{place}: {message}",
			message = note.message,
			place = note.place()
		);
		if !tell_more(last, &text) {
			self.leave_out();
		}
		true
	}

	pub(crate) fn add_sequel(&mut self, known: Known<'_>, finding: Finding) {
		self.sequel_list
			.push(finding.at(byte_text::path(known.path)));
	}

	pub(crate) fn finish<'run>(mut self, twin_of: impl Fn(&str) -> Vec<&'run str>) -> Guess {
		self.tell_twin(twin_of);
		let has_own = !self.finding_list.is_empty();
		let is_whole = has_own && !self.is_partial;
		let mut report = Report::default();
		for finding in self.finding_list.into_iter().chain(self.sequel_list) {
			report.add(finding);
		}
		let mut finding_list = report.finish().finding_list;
		if finding_list.is_empty() {
			let mut aside = Report::default();
			for finding in self.aside_list {
				aside.add(finding);
			}
			finding_list = aside.finish().finding_list;
		}
		if finding_list.is_empty() {
			return Guess::default();
		}
		Guess {
			finding_list: finding_list
				.into_iter()
				.map(|finding| Finding {
					is_guess: true,
					..finding
				})
				.collect(),
			is_whole,
			left_out: self.left_out,
		}
	}

	pub(crate) fn has_failure(&self, path: &str) -> bool {
		self.of_path(path)
			.any(|finding| finding.severity != Severity::Info)
	}

	pub(crate) fn has_place(&self, path: &str, line: Option<u32>) -> bool {
		self.place_map.contains_key(&(byte_text::path(path), line))
	}

	pub(crate) fn holds(&self, path: &str, message: &str) -> bool {
		self.of_path(path).take(LOOK_LIMIT).any(|finding| {
			is_told(finding, message)
				|| (is_telling(&finding.message) && message.contains(&finding.message))
		})
	}

	pub(crate) const fn is_empty(&self) -> bool {
		self.finding_list.is_empty()
	}

	pub(crate) const fn is_full(&self) -> bool {
		self.finding_list.len() >= FINDING_LIMIT
	}

	pub(crate) const fn leave_out(&mut self) {
		self.left_out.count = self.left_out.count.saturating_add(1);
	}

	pub(crate) fn leave_out_path(&mut self, known: Known<'_>) {
		if self.path_set.insert(byte_text::path(known.path)) {
			self.leave_out();
		}
	}

	pub(crate) const fn mark_cut(&mut self, is_cut: bool) {
		self.left_out.is_cut |= is_cut;
	}

	pub(crate) const fn mark_partial(&mut self) {
		self.is_partial = true;
	}

	fn of_path(&self, path: &str) -> impl Iterator<Item = &Finding> {
		self.path_map
			.get(&byte_text::path(path))
			.into_iter()
			.flatten()
			.filter_map(|position| self.finding_list.get(*position))
	}

	fn tell_twin<'run>(&mut self, twin_of: impl Fn(&str) -> Vec<&'run str>) {
		let mut told_set = HashSet::new();
		for finding in &mut self.finding_list {
			let Some(path) = finding
				.path
				.clone()
				.filter(|path| !self.sure_set.contains(path) && told_set.insert(path.clone()))
			else {
				continue;
			};
			let twin_list = twin_of(&byte_text::of_path(&path));
			let names_folder = twin_list
				.iter()
				.any(|twin| self.path_set.contains(&byte_text::path(twin)));
			if let Some((first, rest)) = twin_list.split_first().filter(|_| !names_folder) {
				let more = match rest.len() {
					0 => String::new(),
					count => format!(" +{count}"),
				};
				let detail = finding.detail.take().unwrap_or_default();
				finding.detail = Some(format!(
					"or {first}{more}, the output does not tell which\n{detail}"
				));
			}
		}
	}
}

fn is_told(finding: &Finding, message: &str) -> bool {
	finding.message.contains(message)
		|| finding
			.detail
			.as_ref()
			.is_some_and(|detail| detail.contains(message))
}

const fn is_same_column(left: Option<u32>, right: Option<u32>) -> bool {
	match (left, right) {
		(Some(one), Some(other)) => one == other,
		(None, _) | (_, None) => true,
	}
}

fn merge(known: &mut Finding, other: &Finding) -> bool {
	known.column = known.column.or(other.column);
	if is_told(known, &other.message) {
		return true;
	}
	if known.message.is_empty() {
		known.message.clone_from(&other.message);
		known.severity = other.severity;
		known.code.clone_from(&other.code);
		return true;
	}
	known.severity =
		Severity::stronger(Some(known.severity), Some(other.severity)).unwrap_or_default();
	tell_more(known, &other.message)
}

fn tell_more(finding: &mut Finding, text: &str) -> bool {
	let detail = finding.detail.get_or_insert_default();
	if detail.lines().count() >= DETAIL_LIMIT {
		return false;
	}
	if !detail.is_empty() {
		detail.push('\n');
	}
	detail.push_str(text);
	true
}
