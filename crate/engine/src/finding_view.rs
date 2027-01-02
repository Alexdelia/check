use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};

use finding::Finding;
use proc::ReportRowHandle;
use ui::{Fragment, Notice, prose, resource};

use crate::finding_group::FindingGroup;
use crate::finding_notice::{finding_notice, finding_notice_with};
use crate::message::message;

pub(crate) const CHECK_LIMIT: usize = 30;
pub(crate) const RUN_LIMIT: usize = 60;
pub(crate) const UNFORMATTED: &str = "not formatted";
const UNFORMATTED_LIMIT: usize = 10;

type Told = (String, Option<String>, String);

#[derive(Clone, Copy, Debug)]
pub(crate) struct DetailRule<'run> {
	pub hint: Option<&'run str>,
	pub limit: usize,
}

#[derive(Debug, Default)]
pub(crate) struct FindingView {
	hidden: Cell<usize>,
	shown: Cell<usize>,
	told: RefCell<HashMap<Told, String>>,
}

#[derive(Debug, Default)]
struct Sorted<'finding> {
	far: Vec<&'finding Finding>,
	near: Vec<FindingGroup<'finding>>,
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
				.saturating_add(hidden_count(&sorted.near, shown))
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
		let mut near_list = Vec::new();
		let mut sorted = Sorted::default();
		for finding in finding_list.iter().copied() {
			if let Some(teller) = self.teller(name, finding) {
				if teller != name {
					let count = sorted.repeated.entry(teller).or_default();
					*count = count.saturating_add(1);
				}
			} else if is_touched(finding) {
				near_list.push(finding);
			} else {
				sorted.far.push(finding);
			}
		}
		if near_list.is_empty() {
			near_list.append(&mut sorted.far);
		}
		let mut unformatted = 0_usize;
		let (kept, left_out) = near_list.into_iter().partition(|finding| {
			if finding.message == UNFORMATTED {
				unformatted = unformatted.saturating_add(1);
			}
			finding.message != UNFORMATTED || unformatted <= UNFORMATTED_LIMIT
		});
		Sorted {
			near: FindingGroup::list(kept),
			unformatted: left_out,
			..sorted
		}
	}

	pub(crate) fn tell(
		&self,
		row: &ReportRowHandle<'_>,
		name: &str,
		finding_list: &[&Finding],
		detail: DetailRule<'_>,
		is_touched: &dyn Fn(&Finding) -> bool,
	) {
		let sorted = self.sorted(name, finding_list, is_touched);
		let mut notice_list = sorted.notice_list(detail.limit);
		let shown = self.count(&sorted, notice_list.len());
		if let Some(last) = shown
			.checked_sub(1)
			.and_then(|position| notice_list.get_mut(position))
		{
			last.help = detail.hint.map(|text| prose!("{}", message(text)));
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
	fn notice_list(&self, detail_limit: usize) -> Vec<Notice> {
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
			.enumerate()
			.map(|(position, group)| group_notice(group, position < detail_limit))
			.chain(summary_list.into_iter().flatten().map(Notice::from))
			.chain(repeated_list.map(Notice::from))
			.collect()
	}
}

fn group_notice(group: &FindingGroup<'_>, has_detail: bool) -> Notice {
	let also = group.also_text();
	if has_detail {
		return finding_notice_with(group.first(), false, also.as_deref());
	}
	let named = Finding {
		detail: None,
		..group.first().clone()
	};
	finding_notice_with(&named, false, also.as_deref())
}

fn hidden_count(group_list: &[FindingGroup<'_>], shown: usize) -> usize {
	group_list
		.iter()
		.enumerate()
		.map(|(position, group)| {
			if position < shown {
				group.hidden()
			} else {
				group.count()
			}
		})
		.sum()
}

pub(crate) fn counted(count: usize) -> Fragment {
	resource::number(u64::try_from(count).unwrap_or(u64::MAX))
}
