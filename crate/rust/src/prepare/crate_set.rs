use std::ffi::OsString;
use std::path::Path;

use capture::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner};

use crate::prepare::crate_failure::CrateFailure;

const ALL_FEATURE: &str = "--all-features";
pub const DOWNLOAD: &str = "download";
const HOST_LINE: &str = "host: ";
const LABEL: &str = "crate";
const LOCKED: &str = "--locked";
const OFFLINE: &str = "--offline";

#[derive(Clone, Copy, Debug)]
pub struct CrateRequest<'run> {
	pub caller_list: &'run [(OsString, OsString)],
	pub directory: &'run Path,
	pub env_list: &'run [(OsString, OsString)],
	pub is_all_feature: bool,
	pub is_locked: bool,
	pub is_offline: bool,
	pub target_list: &'run [String],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CrateSetEnd {
	Behind,
	Ready,
	Stopped,
	Unavailable(String),
	Unread,
}

struct CrateSet<'run> {
	request: &'run CrateRequest<'run>,
	step: &'run dyn StepRunner,
	target_list: Vec<String>,
}

#[derive(Clone, Copy)]
struct Wish {
	is_all_feature: bool,
	is_offline: bool,
}

impl CrateSet<'_> {
	fn argument_list(&self, wish: Wish) -> Vec<String> {
		let flag = |is_wanted: bool, text: &str| is_wanted.then(|| text.to_owned());
		["metadata", "--format-version", "1"]
			.map(str::to_owned)
			.into_iter()
			.chain(
				self.target_list
					.iter()
					.flat_map(|target| ["--filter-platform".to_owned(), target.clone()]),
			)
			.chain(flag(self.request.is_locked, LOCKED))
			.chain(flag(wish.is_all_feature, ALL_FEATURE))
			.chain(flag(wish.is_offline, OFFLINE))
			.collect()
	}

	fn asked(&self, wish: Wish) -> LocalFuture<'_, Result<Captured, CrateSetEnd>> {
		let (env_list, label) = if wish.is_offline {
			(self.request.env_list, LABEL)
		} else {
			(self.request.caller_list, DOWNLOAD)
		};
		let call = call_with(self.request.directory, "cargo", env_list)
			.argument_list(self.argument_list(wish));
		Box::pin(async move { ran(self.step.run(Step::new(label, call)).await) })
	}

	fn end(&self) -> LocalFuture<'_, CrateSetEnd> {
		Box::pin(async move {
			let end = self.found(self.request.is_all_feature).await;
			if self.request.is_all_feature && matches!(end, CrateSetEnd::Unavailable(_)) {
				let plain = self.found(false).await;
				if plain == CrateSetEnd::Ready {
					return plain;
				}
			}
			end
		})
	}

	fn found(&self, is_all_feature: bool) -> LocalFuture<'_, CrateSetEnd> {
		Box::pin(async move {
			let offline = Wish {
				is_all_feature,
				is_offline: true,
			};
			match self.asked(offline).await {
				Err(end) => return end,
				Ok(captured) if captured.passed() => return CrateSetEnd::Ready,
				Ok(captured) if self.request.is_offline => {
					return match CrateFailure::of(&captured.error_text()) {
						CrateFailure::Behind => CrateSetEnd::Behind,
						CrateFailure::Machine(_) | CrateFailure::Project => {
							CrateSetEnd::Unavailable("not all are here".to_owned())
						}
					};
				}
				Ok(_) => {}
			}
			let online = Wish {
				is_offline: false,
				..offline
			};
			match self.asked(online).await {
				Err(end) => end,
				Ok(captured) if captured.passed() => CrateSetEnd::Ready,
				Ok(captured) => match CrateFailure::of(&captured.error_text()) {
					CrateFailure::Behind => CrateSetEnd::Behind,
					CrateFailure::Machine(cause) => CrateSetEnd::Unavailable(cause),
					CrateFailure::Project => CrateSetEnd::Unread,
				},
			}
		})
	}
}

pub(super) fn call_with(
	directory: &Path,
	program: &str,
	env_list: &[(OsString, OsString)],
) -> Call {
	env_list.iter().fold(
		Call::new(program, directory).env_clear(),
		|call, (name, value)| call.env(name, value),
	)
}

fn host<'run>(
	request: &'run CrateRequest<'run>,
	step: &'run dyn StepRunner,
) -> LocalFuture<'run, Result<Option<String>, CrateSetEnd>> {
	let call = call_with(request.directory, "rustc", request.env_list).argument("-vV");
	Box::pin(async move {
		let captured = ran(step.run(Step::new("host", call)).await)?;
		Ok(captured
			.text()
			.lines()
			.find_map(|line| line.strip_prefix(HOST_LINE))
			.map(str::to_owned))
	})
}

pub fn prepared_crate_set<'run>(
	request: &'run CrateRequest<'run>,
	step: &'run dyn StepRunner,
) -> LocalFuture<'run, CrateSetEnd> {
	Box::pin(async move {
		let host = match host(request, step).await {
			Ok(host) => host,
			Err(end) => return end,
		};
		CrateSet {
			request,
			step,
			target_list: host
				.into_iter()
				.chain(request.target_list.iter().cloned())
				.collect(),
		}
		.end()
		.await
	})
}

fn ran(end: StepEnd) -> Result<Captured, CrateSetEnd> {
	match end {
		StepEnd::NotStarted(_) => Err(CrateSetEnd::Unread),
		StepEnd::Ran(captured) => Ok(captured),
		StepEnd::Stopped => Err(CrateSetEnd::Stopped),
		StepEnd::TimedOut(_) => Err(CrateSetEnd::Unavailable("no answer in time".to_owned())),
	}
}
