use serde_json::from_str;

use crate::document::{Span, span_iter};
use crate::guess::collection::Collection;
use crate::guess::line_tone::is_bad;
use crate::guess::page::shortened;
use crate::guess::resolver::Resolver;
use crate::report::Report;
use crate::tool;
use crate::tool::json_walk::Walked;
use crate::tool::sarif::Address;
use crate::tool::sarif_document::Sarif;
use crate::{Finding, Severity, byte_text};

pub(crate) const SARIF_KEY: &str = "\"runs\"";
const SUMMARY_LIST: &[&str] = &[
	"aborting due to ",
	"could not compile ",
	"For more information about ",
];
const LOST_LIMIT: usize = 10_000;

pub(crate) struct DocumentReader<'read, 'run> {
	pub collection: &'read mut Collection,
	pub lost: usize,
	pub resolver: &'read Resolver<'run>,
}

impl DocumentReader<'_, '_> {
	fn add(&mut self, finding: Finding, address_list: &[&str]) {
		let known = address_list
			.iter()
			.find_map(|address| self.resolver.path(address));
		match known {
			Some(found) if finding.severity == Severity::Info && finding.code.is_none() => {
				self.collection.add_aside(found, finding);
			}
			Some(found) => self.collection.add(found, finding),
			None if finding.severity == Severity::Info => {}
			None => {
				self.lost = self.lost.saturating_add(1);
				self.collection.leave_out();
			}
		}
	}

	fn add_bare(&mut self, address_list: &[&str]) {
		if address_list
			.iter()
			.any(|address| self.resolver.path(address).is_some())
		{
			self.collection.leave_out();
		}
	}

	pub(crate) fn gap_list<'text>(&mut self, text: &'text str) -> Vec<&'text str> {
		let mut gap_list = Vec::new();
		for span in span_iter(text) {
			if self.is_done() {
				self.collection.mark_cut(true);
				break;
			}
			match span {
				Span::Document(document) => self.read(document),
				Span::Text(gap) => gap_list.push(gap),
			}
		}
		gap_list
	}

	const fn is_done(&self) -> bool {
		self.collection.is_full() || self.lost >= LOST_LIMIT
	}

	fn read(&mut self, document: &str) {
		let sarif = document
			.contains(SARIF_KEY)
			.then(|| from_str::<Sarif>(document).ok())
			.flatten();
		let has_finding = match sarif {
			Some(found) => self.read_sarif(found),
			None => self.read_walked(document),
		};
		let is_summary = SUMMARY_LIST.iter().any(|text| document.contains(text));
		if !has_finding && !is_summary && is_bad(shortened(document)) {
			self.collection.mark_partial();
		}
	}

	fn read_sarif(&mut self, mut sarif: Sarif) -> bool {
		for result_list in sarif.runs.iter_mut().filter_map(|run| run.results.as_mut()) {
			self.collection.mark_cut(result_list.len() > LOST_LIMIT);
			result_list.truncate(LOST_LIMIT);
		}
		let mut report = Report::default();
		tool::sarif::read(&sarif, Address::Uri, &mut report);
		let finding_list = report.finish().finding_list;
		let has_finding = !finding_list.is_empty();
		for finding in finding_list {
			let address = finding.path.as_deref().map(byte_text::of_path);
			self.add(finding, &Vec::from_iter(address.as_deref()));
		}
		has_finding
	}

	fn read_walked(&mut self, document: &str) -> bool {
		let mut draft_list = from_str::<Walked>(document).unwrap_or_default().draft_list;
		draft_list.retain(|draft| draft.finding.line.is_some() || !draft.place_list.is_empty());
		let has_finding = !draft_list.is_empty();
		for draft in draft_list {
			if self.is_done() {
				self.collection.mark_cut(true);
				break;
			}
			let address_list: Vec<&str> =
				draft.place_list.iter().map(|place| &*place.text).collect();
			if draft.is_bare() {
				self.add_bare(&address_list);
			} else {
				self.add(draft.finding, &address_list);
			}
		}
		has_finding
	}
}
