use std::ffi::OsString;
use std::path::PathBuf;

use capture::LocalFuture;
use finding::Finding;
use once::{Key, KeyEncoder};
use serde::{Deserialize, Serialize};

use crate::coverage_export::{CoverageData, CoverageExport};
use crate::coverage_gap::gap_list;
use crate::coverage_ignore::ignore_pattern;
use crate::failure_finding::ProjectFolder;
use crate::gap_finding::gap_finding_list;
use crate::llvm_tool::{LlvmTool, TOOL_HELP};
use crate::object_hash_map::ObjectHashMap;
use crate::profile_store::{ProfileMap, merge};
use crate::selection::Choice;
use crate::test_build::first_line;
use crate::test_end::{Halted, broken, output_text};
use crate::toolbox::{EnvMap, ToolCall, Toolbox};
use crate::{CoverageFloor, CoverageReport, TestMemory};

const DOMAIN: &str = "check-rust-coverage";
const MERGED_NAME: &str = "all.profdata";
const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub(crate) struct CoverageVerdict {
	pub finding_list: Vec<Finding>,
	pub report: CoverageReport,
}

pub(crate) struct CoverageJudge<'run> {
	pub floor: CoverageFloor,
	pub folder: ProjectFolder<'run>,
	pub hash_map: &'run ObjectHashMap,
	pub is_kept: bool,
	pub memory: &'run dyn TestMemory,
	pub tool: &'run LlvmTool,
	pub toolbox: &'run Toolbox<'run>,
}

impl CoverageJudge<'_> {
	fn export<'run>(
		&'run self,
		merged: Option<PathBuf>,
		extra: Option<&'run str>,
	) -> LocalFuture<'run, Halted<CoverageData>> {
		Box::pin(async move {
			let profile = merged.map_or_else(
				|| OsString::from("-empty-profile"),
				|path| {
					let mut argument = OsString::from("-instr-profile=");
					argument.push(path);
					argument
				},
			);
			let object_list = self
				.hash_map
				.keys()
				.flat_map(|path| ["-object".into(), OsString::from(path)]);
			let ignore = ignore_pattern(
				self.toolbox.request,
				&self.folder.workspace.to_string_lossy(),
			);
			let captured = self
				.toolbox
				.run(ToolCall {
					argument_list: ["export", "-format=text", "-skip-expansions"]
						.map(OsString::from)
						.into_iter()
						.chain(extra.map(OsString::from))
						.chain([profile])
						.chain(object_list)
						.chain([format!("-ignore-filename-regex={ignore}").into()])
						.collect(),
					env: &EnvMap::new(),
					help: TOOL_HELP,
					label: "report coverage",
					line: None,
					program: self.tool.cov.as_os_str(),
				})
				.await?;
			if !captured.passed() {
				let text = output_text(&captured);
				return Err(broken(
					format!(
						"llvm-cov cannot report the coverage: {reason}",
						reason = first_line(&text)
					),
					text,
				));
			}
			serde_json::from_slice::<CoverageExport>(&captured.stdout)
				.ok()
				.and_then(|export| export.data.into_iter().next())
				.ok_or_else(|| broken("cannot read the report of llvm-cov", captured.error_text()))
		})
	}

	pub(crate) fn judge<'run>(
		&'run self,
		choice_list: &'run [Choice<'run>],
		fresh_map: &'run ProfileMap,
	) -> LocalFuture<'run, Halted<CoverageVerdict>> {
		Box::pin(async move {
			let name = self.memo_name(choice_list);
			let known = (!self.toolbox.request.force)
				.then(|| self.memory.memo(&name))
				.flatten()
				.and_then(|memo| serde_json::from_slice(&memo).ok());
			if let Some(verdict) = known {
				return Ok(verdict);
			}
			let merged = self.merged(choice_list, fresh_map).await?;
			let total = self
				.export(merged.clone(), Some("-summary-only"))
				.await?
				.totals;
			let report = CoverageReport {
				floor: self.floor,
				function: total.functions.into(),
				line: total.lines.into(),
				region: total.regions.into(),
			};
			let finding_list = if report.passed() {
				Vec::new()
			} else {
				let data = self.export(merged, None).await?;
				below_floor(&report, &data, self.folder)
			};
			let verdict = CoverageVerdict {
				finding_list,
				report,
			};
			if self.is_kept
				&& let Ok(memo) = serde_json::to_vec(&verdict)
			{
				let _: Option<()> = self.memory.set_memo(&name, &memo).ok();
			}
			Ok(verdict)
		})
	}

	fn memo_name(&self, choice_list: &[Choice<'_>]) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		for floor in [self.floor.function, self.floor.line, self.floor.region] {
			encoder.push_byte_list(&floor.to_le_bytes());
		}
		encoder.push_count(choice_list.len());
		for choice in choice_list {
			encoder.push_key(&choice.key);
		}
		for hash in self.hash_map.values() {
			encoder.push_key(&hash.code);
			encoder.push_key(&hash.coverage);
		}
		encoder.key()
	}

	fn merged<'run>(
		&'run self,
		choice_list: &'run [Choice<'run>],
		fresh_map: &'run ProfileMap,
	) -> LocalFuture<'run, Halted<Option<PathBuf>>> {
		Box::pin(async move {
			let mut source_list = Vec::new();
			for choice in choice_list {
				let profile = fresh_map
					.get(&choice.key)
					.filter(|path| path.is_file())
					.cloned()
					.or_else(|| self.memory.profile(&choice.key))
					.ok_or_else(|| {
						broken(
							format!(
								"the stored coverage of {id} is gone, run again",
								id = choice.binary.id
							),
							"",
						)
					})?;
				if profile
					.metadata()
					.map_or(true, |metadata| metadata.len() > 0)
				{
					source_list.push(profile);
				}
			}
			if source_list.is_empty() {
				return Ok(None);
			}
			let merged = self.toolbox.request.scratch.join(MERGED_NAME);
			merge(self.toolbox, self.tool, &source_list, &merged).await?;
			Ok(Some(merged))
		})
	}
}

fn below_floor(
	report: &CoverageReport,
	data: &CoverageData,
	folder: ProjectFolder<'_>,
) -> Vec<Finding> {
	let total = report
		.metric_list()
		.into_iter()
		.filter(|metric| !metric.met)
		.map(|metric| metric.text)
		.collect::<Vec<_>>()
		.join("; ");
	let mut finding_list = gap_finding_list(report, &gap_list(data), folder);
	finding_list.push(Finding::error(total));
	finding_list
}
