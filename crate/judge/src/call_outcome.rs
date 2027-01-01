use std::path::Path;
use std::sync::Arc;

use capture::{Captured, LocalFuture, StepEnd};
use finding::{Finding, ProjectFile};
use setting::ToolCommand;

use crate::answer::{Answer, CallEnd};
use crate::call_place::CallPlace;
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
	pub command: &'call ToolCommand,
	pub directory: &'call Path,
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
			warning_fails: self.command.warning_fails,
		};
		let (companion_list, finding_list): (Vec<Finding>, Vec<Finding>) = reading
			.parsed
			.finding_list
			.iter()
			.cloned()
			.partition(|finding| self.place.is_companion(finding));
		let fails = |list: &[Finding]| list.iter().any(|finding| rule.fails(finding));
		Answer {
			code,
			passed: has_pass_code || (finding_list.is_empty() && fails(&companion_list)),
			finding_list,
			guess: Arc::clone(&reading.guess),
			text: reading.parsed.text.clone(),
			unread: reading.unread,
		}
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
