use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use finding::{Finding, LeftOut, Severity};
use jiff::Timestamp;
use once::{Key, KeyEncoder};
use plan::{PlanState, PlannedCheck, ReadyCheck};
use rust::PackageGraph;
use serde::{Deserialize, Serialize};
use tree::Tree;
use workspace::{BaseDefinition, BaseTree};

use crate::check_end::{CheckEnd, Verdict};
use crate::check_run::CheckRun;
use crate::opened::Opened;

const DOMAIN: &str = "check finding of a tree";
const KEPT: usize = 1;
const SOURCE: &str = "rs";
const VERSION: u32 = 1;

struct OldFinding<'run> {
	opened: &'run Opened,
	ready: &'run ReadyCheck,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct Told {
	code: String,
	message: String,
	path: PathBuf,
}

type ToldMap = BTreeMap<Told, usize>;

impl<'run> OldFinding<'run> {
	fn base(&self) -> Option<&'run BaseTree> {
		let workspace = &self.opened.workspace;
		workspace
			.base
			.as_ref()
			.filter(|_| self.opened.scope.whole.is_none() && self.opened.scope.base.is_some())
	}

	fn base_map(&self, base: &BaseTree) -> ToldMap {
		self.opened
			.store
			.store()
			.record_list(&self.key(&base.tree))
			.ok()
			.and_then(|record_list| serde_json::from_slice::<Vec<Told>>(record_list.last()?).ok())
			.map_or_default(counted_map)
	}

	fn graph(&self, base: &BaseTree) -> Option<PackageGraph> {
		let workspace = &self.opened.workspace;
		let is_source_only = self.opened.scope.touched_set.iter().all(|path| {
			path.extension() == Some(OsStr::new(SOURCE))
				|| (workspace.listing.tree.contains(path) && !self.ready.input_set.contains(path))
		});
		if base.definition != BaseDefinition::Same || !is_source_only {
			return None;
		}
		let path_list = workspace.listing.tree.iter().map(|(path, _)| path);
		PackageGraph::read(path_list, &|path| {
			fs::read_to_string(workspace.root.join(path)).ok()
		})
	}

	fn judged(&self, end: CheckEnd) -> CheckEnd {
		let Some(base) = self.base().filter(|_| is_whole_answer(&end)) else {
			return end;
		};
		let touched_set = &self.opened.scope.touched_set;
		let mut base_map = self.base_map(base);
		let graph = self.graph(base);
		let (old_list, finding_list): (Vec<Finding>, Vec<Finding>) =
			end.finding_list.into_iter().partition(|finding| {
				let Some(told) = told(finding).filter(|known| !touched_set.contains(&known.path))
				else {
					return false;
				};
				base.tree.contains(&told.path)
					&& (take(&mut base_map, &told)
						|| graph
							.as_ref()
							.is_some_and(|known| is_apart(known, &told.path, touched_set)))
			});
		CheckEnd {
			old: old_list.len(),
			verdict: if finding_list.is_empty() {
				Verdict::Passed
			} else {
				end.verdict
			},
			finding_list,
			..end
		}
	}

	fn keep(&self, end: &CheckEnd, now: Timestamp) -> io::Result<()> {
		if !is_whole_answer(end) {
			return Ok(());
		}
		let told_list: Vec<Told> = end.finding_list.iter().filter_map(told).collect();
		self.opened.store.store().push_record(
			&self.key(&self.opened.workspace.listing.tree),
			&serde_json::to_vec(&told_list)?,
			KEPT,
			now,
		)
	}

	fn key(&self, tree: &Tree) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_key(&self.ready.identity);
		for (path, entry) in tree.iter() {
			encoder.push_byte_list(path.as_os_str().as_bytes());
			encoder.push_byte_list(entry.id.as_bytes());
		}
		encoder.key()
	}
}

pub(crate) fn against_base(run: &CheckRun<'_>, planned: &PlannedCheck, end: CheckEnd) -> CheckEnd {
	let opened = run.opened;
	match &planned.state {
		PlanState::Ready(ready) if planned.check.is_cargo_build() => {
			let found = OldFinding { opened, ready };
			if let Err(error) = found.keep(&end, run.session.clock().now()) {
				run.warn_cache(&error);
			}
			found.judged(end)
		}
		PlanState::Blocked(_) | PlanState::Ready(_) | PlanState::Skipped(_) => end,
	}
}

fn counted_map(told_list: Vec<Told>) -> ToldMap {
	let mut told_map = ToldMap::new();
	for told in told_list {
		let count = told_map.entry(told).or_default();
		*count = count.saturating_add(1);
	}
	told_map
}

fn is_apart(graph: &PackageGraph, path: &Path, touched_set: &BTreeSet<PathBuf>) -> bool {
	let is_source = |touched: &&PathBuf| touched.extension() == Some(OsStr::new(SOURCE));
	let touched_owner: Option<BTreeSet<&Path>> = touched_set
		.iter()
		.filter(is_source)
		.map(|touched| graph.owner(touched))
		.collect();
	touched_owner
		.zip(graph.owner(path))
		.is_some_and(|(owner_set, own)| graph.reached_set(own).is_disjoint(&owner_set))
}

fn is_lint(code: &str) -> bool {
	code.strip_prefix('E').is_none_or(|number| {
		number.is_empty() || !number.bytes().all(|digit| digit.is_ascii_digit())
	})
}

fn is_whole_answer(end: &CheckEnd) -> bool {
	end.verdict == Verdict::Failed
		&& end.left_out == LeftOut::NOTHING
		&& !end.finding_list.is_empty()
}

fn take(told_map: &mut ToldMap, told: &Told) -> bool {
	let Some(count) = told_map.get_mut(told).filter(|count| **count > 0) else {
		return false;
	};
	*count = count.saturating_sub(1);
	true
}

fn told(finding: &Finding) -> Option<Told> {
	let code = finding.code.as_ref().filter(|code| is_lint(code))?;
	(finding.severity != Severity::Error).then_some(Told {
		code: code.clone(),
		message: finding.message.clone(),
		path: finding.path.clone()?,
	})
}
