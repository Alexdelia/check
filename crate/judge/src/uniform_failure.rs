use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use finding::bare_message;

use crate::answer::Answer;
use crate::finding_rule::has_project_path;
use crate::unfailed_report::unfailed_report;

const HALF_COUNT: usize = 2;

#[derive(Clone, Debug)]
struct Split {
	alike_count: usize,
	edge_list: Vec<PathBuf>,
	file_count: usize,
	first_list: Vec<PathBuf>,
	text: String,
}

#[derive(Clone, Debug)]
pub(crate) struct FirstFailure {
	pub message: String,
	pub text: String,
}

#[derive(Debug, Default)]
pub(crate) struct UniformFailure {
	failed_list: Vec<PathBuf>,
	first: Option<FirstFailure>,
	is_broken_up: bool,
	probe_set: BTreeSet<PathBuf>,
	probed_list: Vec<PathBuf>,
	reads_tap: bool,
	split_list: Vec<Split>,
}

impl UniformFailure {
	pub(crate) fn add(&mut self, batch: &[PathBuf], answer: &Answer) -> Vec<PathBuf> {
		let text = without_name(&answer.text, batch);
		let is_new = self.first.as_ref().is_some_and(|known| known.text != text);
		if answer.passed || is_new || text.trim().is_empty() {
			self.is_broken_up = true;
			return Vec::new();
		}
		let names_place = text != answer.text || answer.finding_list.iter().any(has_project_path);
		let _: &mut FirstFailure = self.first.get_or_insert_with(|| FirstFailure {
			message: if self.reads_tap {
				told_first(answer)
			} else {
				first_error(&answer.text)
			},
			text: text.clone(),
		});
		let half = self
			.split_list
			.iter_mut()
			.find(|split| {
				batch
					.first()
					.is_some_and(|file| split.first_list.contains(file))
			})
			.filter(|split| !names_place && split.text == text);
		let Some(split) = half else {
			return Vec::new();
		};
		split.alike_count = split.alike_count.saturating_add(1);
		let is_worth_a_probe = split.alike_count == HALF_COUNT
			&& split.edge_list.len() < split.file_count
			&& !self.is_broken_up
			&& self.probed_list.is_empty()
			&& self.probe_set.is_empty();
		if !is_worth_a_probe {
			return Vec::new();
		}
		self.probe_set = split.edge_list.iter().cloned().collect();
		split.edge_list.clone()
	}

	pub(crate) fn failed_list(&self) -> &[PathBuf] {
		&self.failed_list
	}

	pub(crate) fn is_probing(&self) -> bool {
		!self.probe_set.is_empty() && !self.is_broken_up
	}

	pub(crate) fn new(reads_tap: bool) -> Self {
		Self {
			reads_tap,
			..Self::default()
		}
	}

	pub(crate) fn probe(&mut self, file: &Path, answer: &Answer) {
		let is_alike = self
			.first
			.as_ref()
			.is_some_and(|known| !answer.passed && known.text == answer.text);
		self.is_broken_up |= !is_alike;
		if !answer.passed {
			self.failed_list.push(file.to_path_buf());
		}
		if self.probe_set.remove(file) {
			self.probed_list.push(file.to_path_buf());
		}
	}

	pub(crate) fn proof(&self) -> Option<(&FirstFailure, &[PathBuf])> {
		let is_proven =
			!self.is_broken_up && !self.probed_list.is_empty() && self.probe_set.is_empty();
		self.first
			.as_ref()
			.filter(|_| is_proven)
			.map(|first| (first, self.probed_list.as_slice()))
	}

	pub(crate) fn split(&mut self, batch_list: &[Vec<PathBuf>], text: &str) {
		if batch_list.len() == HALF_COUNT {
			self.split_list.push(Split {
				alike_count: 0,
				edge_list: batch_list
					.iter()
					.flat_map(|batch| edge_list(batch))
					.collect(),
				file_count: batch_list.iter().map(Vec::len).sum(),
				first_list: batch_list
					.iter()
					.filter_map(|batch| batch.first().cloned())
					.collect(),
				text: text.to_owned(),
			});
		}
	}
}

fn edge_list(batch: &[PathBuf]) -> Vec<PathBuf> {
	match batch {
		[] => Vec::new(),
		[only] => vec![only.clone()],
		[first, .., last] => vec![first.clone(), last.clone()],
	}
}

fn first_error(text: &str) -> String {
	let line_list: Vec<&str> = text
		.lines()
		.map(str::trim)
		.filter(|line| !line.is_empty())
		.collect();
	line_list
		.iter()
		.find(|line| bare_message(line) != **line)
		.or_else(|| line_list.first())
		.map_or_else(String::new, |line| bare_message(line).to_owned())
}

fn told_first(answer: &Answer) -> String {
	answer.finding_list.first().map_or_else(
		|| unfailed_report(&answer.text, answer.code).message,
		|finding| finding.message.clone(),
	)
}

fn without_name(text: &str, batch: &[PathBuf]) -> String {
	let mut name_list: Vec<String> = batch
		.iter()
		.map(|file| file.to_string_lossy().into_owned())
		.collect();
	name_list.sort_by_key(|name| Reverse(name.len()));
	name_list
		.iter()
		.fold(text.to_owned(), |rest, name| rest.replace(name, ""))
}
