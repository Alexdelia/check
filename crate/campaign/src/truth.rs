use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git::Git;
use crate::machine_trouble::machine_trouble;
use crate::mirror::Mirror;
use crate::plan::{PlainCheck, Plan};
use crate::project::{SETTING_FILE, prepared, refreshed};
use crate::reader::{Reader, Reading};
use crate::tree_state::TreeState;
use crate::trouble::Attempt;

const NOT_STARTED_LIST: [i32; 2] = [126, 127];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PlainVerdict {
	Broken(String),
	Failed,
	Passed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct PlainEnd {
	pub cpu_ms: u64,
	pub failed: Vec<String>,
	#[serde(skip)]
	pub raw: String,
	pub test_count: Option<u64>,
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
		let is_crowded = matches!(
			&first.verdict,
			PlainVerdict::Broken(reason) if machine_trouble(reason).is_some()
		);
		if is_crowded {
			self.tried(git, name, check)
		} else {
			Ok(first)
		}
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
		let Reading {
			failed,
			failed_count,
			test_count,
		} = check.reader.read(&raw);
		let named_count = u64::try_from(failed.len()).unwrap_or(u64::MAX);
		let is_known_to_test = self
			.base_map
			.get(name)
			.is_some_and(|base| base.test_count.unwrap_or(0) > 0);
		let verdict = match ended.code {
			None => PlainVerdict::Broken("killed by a signal".to_owned()),
			Some(_) if ended.is_late => PlainVerdict::Broken("no answer in time".to_owned()),
			Some(code) if NOT_STARTED_LIST.contains(&code) => {
				PlainVerdict::Broken(format!("exit {code}: {error}", error = first_error(&raw)))
			}
			Some(0_i32) if !failed.is_empty() => {
				PlainVerdict::Broken("exit 0 and a failing test".to_owned())
			}
			Some(0_i32)
				if check.reader != Reader::Exit
					&& is_known_to_test
					&& test_count.unwrap_or(0) == 0 =>
			{
				PlainVerdict::Broken("exit 0 and no test".to_owned())
			}
			Some(0_i32) => PlainVerdict::Passed,
			Some(_) if failed_count.is_some_and(|count| count > named_count) => {
				PlainVerdict::Broken(format!(
					"{count} failing tests, {named_count} of them can be read",
					count = failed_count.unwrap_or_default()
				))
			}
			Some(_) => machine_trouble(&raw).map_or(PlainVerdict::Failed, |reason| {
				PlainVerdict::Broken(reason.to_owned())
			}),
		};
		Ok(PlainEnd {
			cpu_ms: ended.cpu_ms,
			failed,
			raw,
			test_count,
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

fn first_error(text: &str) -> String {
	text.lines()
		.map(str::trim)
		.find(|line| !line.is_empty())
		.unwrap_or("no output")
		.to_owned()
}
