use std::path::Path;
use std::sync::Arc;

use capture::{Captured, LocalFuture, StepEnd};
use finding::{Finding, Parser, ProjectFile};
use setting::{Check, ToolCommand};
use verdict::finding_key;

use crate::answer::{Answer, CallEnd};
use crate::call_place::CallPlace;
use crate::excluded_finding::{Excluded, Obstacle};
use crate::finding_rule::FindingRule;
use crate::reading::{Reading, ReadingRequest};
use crate::{breakage, exit_rule};

#[derive(Debug)]
pub(crate) struct CallOutcome {
	pub end: CallEnd,
	pub output: String,
	pub remark: Option<String>,
}

pub(crate) struct EndedCall<'call> {
	pub check: &'call Check,
	pub command: &'call ToolCommand,
	pub directory: &'call Path,
	pub is_unit: bool,
	pub place: &'call CallPlace,
	pub program: &'call str,
	pub project_file: &'call ProjectFile,
}

impl CallOutcome {
	pub(crate) const fn silent(end: CallEnd, remark: String) -> Self {
		Self {
			end,
			output: String::new(),
			remark: Some(remark),
		}
	}
}

impl EndedCall<'_> {
	fn answer(&self, code: i32, has_pass_code: bool, reading: &Reading) -> Answer {
		let rule = FindingRule {
			reads_tap: self.command.parser == Parser::Tap,
			warning_fails: self.command.warning_fails,
		};
		let (apart_list, finding_list): (Vec<Finding>, Vec<Finding>) = reading
			.parsed
			.finding_list
			.iter()
			.cloned()
			.partition(|finding| self.place.is_companion(finding) || self.is_left_out(finding));
		let fails = |list: &[Finding]| list.iter().any(|finding| rule.fails(finding));
		let is_all_apart = finding_list.is_empty() && fails(&apart_list);
		let obstacle = self.obstacle(code, reading);
		let passed = has_pass_code || (is_all_apart && obstacle.is_none());
		Answer {
			code,
			left_out: Box::new(Excluded {
				finding_set: apart_list
					.iter()
					.filter(|finding| self.is_left_out(finding))
					.map(finding_key)
					.collect(),
				obstacle: obstacle.filter(|_| is_all_apart && !passed),
			}),
			passed,
			finding_list,
			skipped: reading.parsed.skipped.as_deref().map(Into::into),
			guess: Arc::clone(&reading.guess),
			text: reading.parsed.text.clone(),
			unread: reading.unread,
		}
	}

	fn is_left_out(&self, finding: &Finding) -> bool {
		self.is_unit
			&& finding.path.as_ref().is_some_and(|path| {
				path.is_relative()
					&& self.check.own_exclude.excludes(path)
					&& self.place.root.join(path).exists()
			})
	}

	fn obstacle(&self, code: i32, reading: &Reading) -> Option<Obstacle> {
		if !self.is_unit {
			return None;
		}
		reading.leftover.clone().map(Obstacle::Line).or_else(|| {
			self.command
				.finding_exit_list
				.is_empty()
				.then_some(Obstacle::Exit(code))
		})
	}

	pub(crate) fn outcome(&self, step_end: StepEnd) -> LocalFuture<'_, CallOutcome> {
		Box::pin(async move {
			match step_end {
				StepEnd::NotStarted(cause) => {
					let breakage = if self.place.folder.is_dir() {
						breakage::not_started(self.program, &cause)
					} else {
						breakage::no_folder(self.program, self.directory)
					};
					let remark = breakage.message.clone();
					CallOutcome::silent(CallEnd::Broken(breakage), remark)
				}
				StepEnd::Ran(captured) => self.ran(captured).await,
				StepEnd::Stopped => CallOutcome::silent(CallEnd::Stopped, "stopped".to_owned()),
				StepEnd::TimedOut(captured) => CallOutcome {
					end: CallEnd::TimedOut,
					remark: Some("timed out".to_owned()),
					..self.ran(captured).await
				},
			}
		})
	}

	fn ran(&self, captured: Captured) -> LocalFuture<'_, CallOutcome> {
		Box::pin(async move {
			let code = captured.code;
			let passed = exit_rule::passed(self.command, code);
			let request = ReadingRequest {
				captured,
				is_unit: self.is_unit,
				parser: &self.command.parser,
				passed,
				place: self.place,
				project_file: self.project_file,
			};
			let reading = match request.read().await {
				Ok(reading) => reading,
				Err(cause) => {
					let breakage = breakage::unreadable(self.program, &cause.to_string());
					let remark = breakage.message.clone();
					return CallOutcome::silent(CallEnd::Broken(breakage), remark);
				}
			};
			let end = match (passed, code, reading.parsed.refusal.as_ref()) {
				(Some(_), _, Some(refusal)) => {
					CallEnd::Broken(breakage::refused(self.program, refusal))
				}
				(Some(has_pass_code), Some(known), None) => {
					CallEnd::Judged(self.answer(known, has_pass_code, &reading))
				}
				_ => CallEnd::Broken(breakage::unexpected_end(
					self.program,
					&self.command.parser,
					code,
					&reading.parsed,
				)),
			};
			CallOutcome {
				end,
				output: reading.parsed.text,
				remark: exit_rule::remark(code),
			}
		})
	}
}
