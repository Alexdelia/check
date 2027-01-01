use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git::Git;
use crate::mirror::Mirror;
use crate::plain_verdict::PlainVerdict;
use crate::plan::{PlainCheck, Plan};
use crate::project::{SETTING_FILE, prepared, refreshed};
use crate::reader::Reader;
use crate::tree_state::TreeState;
use crate::trouble::Attempt;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct PlainEnd {
	pub cpu_ms: u64,
	pub failed: Vec<String>,
	#[serde(skip)]
	pub raw: String,
	pub test_count: Option<u64>,
	#[serde(default)]
	pub unread_count: u64,
	pub verdict: PlainVerdict,
	pub wall_ms: u64,
}

pub(crate) type PlainMap = BTreeMap<String, PlainEnd>;

pub(crate) struct Truth<'run> {
	pub base_map: PlainMap,
	pub commit: Option<String>,
	pub fresh: Git<'run>,
	pub git: Git<'run>,
	pub ignored_list: Vec<PathBuf>,
	pub is_stale: bool,
	pub mirror: Mirror,
	pub plan: &'run Plan,
	pub source: &'run str,
	pub trouble_list: Vec<String>,
	pub variant: Option<usize>,
}

impl PlainEnd {
	pub(crate) fn beside(self, first: &Self) -> Self {
		let is_named = !self.failed.is_empty() || self.unread_count > 0;
		let is_same = (&self.failed, self.unread_count) == (&first.failed, first.unread_count);
		if self.verdict.is_crowded() && is_named && is_same {
			Self {
				verdict: PlainVerdict::Failed,
				..self
			}
		} else {
			self
		}
	}
}

impl Truth<'_> {
	pub(crate) fn again(&self, name: &str, check: &PlainCheck) -> Attempt<PlainEnd> {
		self.end(self.git, name, check)
	}

	pub(crate) fn asked(&mut self, wanted: &TreeState, commit: &str) -> Attempt<PlainMap> {
		self.variant = self.variant_of(wanted);
		self.mirror.sync(&self.git, wanted, &self.ignored_list)?;
		if self.commit.as_deref() != Some(commit) {
			self.trouble_list.extend(refreshed(&self.git, self.plan)?);
			self.commit = Some(commit.to_owned());
		}
		self.every_end(self.git)
	}

	pub(crate) fn asked_from_nothing(&mut self, wanted: &TreeState) -> Attempt<PlainMap> {
		self.made_from_nothing(wanted)?;
		self.every_end(self.fresh)
	}

	fn command<'known>(&'known self, name: &str, check: &'known PlainCheck) -> &'known [String] {
		self.variant
			.and_then(|index| self.plan.variant.get(index))
			.and_then(|variant| variant.command.get(name))
			.unwrap_or(&check.command)
	}

	fn end(&self, git: Git<'_>, name: &str, check: &PlainCheck) -> Attempt<PlainEnd> {
		let first = self.tried(git, name, check)?;
		if !first.verdict.is_crowded() {
			return Ok(first);
		}
		Ok(self.tried(git, name, check)?.beside(&first))
	}

	fn every_end(&self, git: Git<'_>) -> Attempt<PlainMap> {
		self.plan
			.check
			.iter()
			.map(|(name, check)| Ok((name.clone(), self.end(git, name, check)?)))
			.collect()
	}

	pub(crate) fn made_from_nothing(&mut self, wanted: &TreeState) -> Attempt<()> {
		prepared(&self.fresh, self.plan, self.source)?;
		Mirror::new().sync(&self.fresh, wanted, &self.ignored_list)?;
		self.trouble_list.extend(refreshed(&self.fresh, self.plan)?);
		Ok(())
	}

	pub(crate) fn once_from_nothing(&self, name: &str, check: &PlainCheck) -> Attempt<PlainEnd> {
		self.end(self.fresh, name, check)
	}

	pub(crate) fn restarted(&mut self) -> Attempt<()> {
		self.commit = None;
		self.is_stale = false;
		self.mirror = Mirror::new();
		prepared(&self.git, self.plan, self.source)
	}

	fn tried(&self, git: Git<'_>, name: &str, check: &PlainCheck) -> Attempt<PlainEnd> {
		let ended = git
			.runner
			.run(&git.place.command(self.command(name, check)))?;
		let raw = ended.text();
		let reading = check.reader.read(&raw);
		let has_to_test = check.reader != Reader::Exit
			&& self
				.base_map
				.get(name)
				.is_some_and(|base| base.test_count.unwrap_or(0) > 0);
		let verdict = PlainVerdict::of(&ended, &raw, &reading, has_to_test);
		let named_count = u64::try_from(reading.failed.len()).unwrap_or(u64::MAX);
		Ok(PlainEnd {
			cpu_ms: ended.cpu_ms,
			failed: reading.failed,
			raw,
			test_count: reading.test_count,
			unread_count: reading
				.failed_count
				.unwrap_or(0)
				.saturating_sub(named_count),
			verdict,
			wall_ms: ended.wall_ms,
		})
	}

	fn variant_of(&self, wanted: &TreeState) -> Option<usize> {
		let state = wanted.file_map.get(Path::new(SETTING_FILE))?;
		self.plan
			.variant
			.iter()
			.position(|variant| variant.setting.as_bytes() == state.content)
	}
}
