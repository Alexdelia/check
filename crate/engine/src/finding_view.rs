use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};

use finding::Finding;
use proc::ReportRowHandle;
use ui::{Fragment, Notice, prose, resource};

use crate::finding_notice::finding_notice;
use crate::message::message;

pub(crate) const CHECK_LIMIT: usize = 30;
pub(crate) const RUN_LIMIT: usize = 60;
pub(crate) const UNFORMATTED: &str = "not formatted";
const UNFORMATTED_LIMIT: usize = 10;

type Told = (String, Option<String>, String);

#[derive(Debug, Default)]
pub(crate) struct FindingView {
	hidden: Cell<usize>,
	shown: Cell<usize>,
	told: RefCell<HashMap<Told, String>>,
}

#[derive(Debug, Default)]
struct Sorted<'finding> {
	far: Vec<&'finding Finding>,
	near: Vec<&'finding Finding>,
	repeated: BTreeMap<String, usize>,
	unformatted: Vec<&'finding Finding>,
}

impl FindingView {
	fn count(&self, sorted: &Sorted<'_>, told: usize) -> usize {
		let room = RUN_LIMIT.saturating_sub(self.shown.get()).min(CHECK_LIMIT);
		let shown = told.min(room);
		self.shown.set(self.shown.get().saturating_add(shown));
		self.hidden.set(
			self.hidden
				.get()
				.saturating_add(sorted.near.len().saturating_sub(shown))
				.saturating_add(sorted.far.len())
				.saturating_add(sorted.unformatted.len()),
		);
		shown
	}

	pub(crate) const fn hidden(&self) -> usize {
		self.hidden.get()
	}

	fn sorted<'finding>(
		&self,
		name: &str,
		finding_list: &[&'finding Finding],
		is_touched: &dyn Fn(&Finding) -> bool,
	) -> Sorted<'finding> {
		let mut sorted = Sorted::default();
		for finding in finding_list.iter().copied() {
			if let Some(teller) = self.teller(name, finding) {
				if teller != name {
					let count = sorted.repeated.entry(teller).or_default();
					*count = count.saturating_add(1);
				}
			} else if is_touched(finding) {
				sorted.near.push(finding);
			} else {
				sorted.far.push(finding);
			}
		}
		if sorted.near.is_empty() {
			sorted.near.append(&mut sorted.far);
		}
		let mut unformatted = 0_usize;
		let (kept, left_out) = sorted.near.into_iter().partition(|finding| {
			if finding.message == UNFORMATTED {
				unformatted = unformatted.saturating_add(1);
			}
			finding.message != UNFORMATTED || unformatted <= UNFORMATTED_LIMIT
		});
		Sorted {
			near: kept,
			unformatted: left_out,
			..sorted
		}
	}

	pub(crate) fn tell(
		&self,
		row: &ReportRowHandle<'_>,
		name: &str,
		finding_list: &[&Finding],
		hint: Option<&str>,
		is_touched: &dyn Fn(&Finding) -> bool,
	) {
		let sorted = self.sorted(name, finding_list, is_touched);
		let mut notice_list = sorted.notice_list();
		let shown = self.count(&sorted, notice_list.len());
		if let Some(last) = shown
			.checked_sub(1)
			.and_then(|position| notice_list.get_mut(position))
		{
			last.help = hint.map(|text| prose!("{}", message(text)));
		}
		for notice in notice_list {
			row.error(notice);
		}
		for finding in sorted.unformatted.iter().chain(&sorted.far) {
			row.error(finding_notice(finding, true));
		}
	}

	fn teller(&self, name: &str, finding: &Finding) -> Option<String> {
		let place = finding.place();
		if place.is_empty() {
			return None;
		}
		let key = (place, finding.code.clone(), finding.message.clone());
		let mut told = self.told.borrow_mut();
		if let Some(teller) = told.get(&key) {
			return Some(teller.clone());
		}
		drop(told.insert(key, name.to_owned()));
		None
	}
}

impl Sorted<'_> {
	fn notice_list(&self) -> Vec<Notice> {
		let summary_list = [
			(!self.unformatted.is_empty())
				.then(|| prose!("+{} more not formatted", counted(self.unformatted.len()))),
			(!self.far.is_empty())
				.then(|| prose!("{} in files not touched", counted(self.far.len()))),
		];
		let repeated_list = self
			.repeated
			.iter()
			.map(|(teller, count)| prose!("{} same as {}", counted(*count), message(teller)));
		self.near
			.iter()
			.map(|finding| finding_notice(finding, false))
			.chain(summary_list.into_iter().flatten().map(Notice::from))
			.chain(repeated_list.map(Notice::from))
			.collect()
	}
}

pub(crate) fn counted(count: usize) -> Fragment {
	resource::number(u64::try_from(count).unwrap_or(u64::MAX))
}
