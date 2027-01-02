use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use capture::{LocalFuture, on_thread};
use environment::toolchain_lock;
use lockfile::{Waiter, locked};
use once::{Key, KeyEncoder};
use plan::{PlanState, PlannedCheck, ReadyCheck};
use rust::{ToolchainEnd, ToolchainRequest, installed_toolchain, lacking_component};
use setting::Kind;

use crate::check_end::Warning;
use crate::check_run::CheckRun;
use crate::crate_step::caller_list;
use crate::prepare_lane::PrepareLane;

const DOMAIN: &str = "check toolchain component";
const LANE: &str = "toolchain";
const PROGRAM_LIST: [(&str, &str); 2] = [("clippy", "clippy"), ("rustfmt", "rustfmt")];
const VERSION: u32 = 1;
const WAIT_LIMIT: Duration = Duration::from_hours(1);

pub(crate) type RefusedMap = BTreeMap<String, String>;

pub(crate) struct ToolchainStep<'run> {
	pub run: &'run CheckRun<'run>,
}

struct Asked<'run> {
	component: &'static str,
	directory: PathBuf,
	env_list: Vec<(OsString, OsString)>,
	key: Key,
	name: &'run str,
}

impl ToolchainStep<'_> {
	pub(crate) fn absent_set(&self) -> BTreeSet<(PathBuf, String)> {
		open_list(self.run)
			.filter_map(|(planned, ready)| {
				let name = ready.environment.absent_toolchain()?;
				Some((planned.check.directory.clone(), name.to_owned()))
			})
			.collect()
	}

	fn asked_list(&self) -> Vec<Asked<'_>> {
		open_list(self.run)
			.filter_map(|(planned, ready)| {
				let toolchain = ready.environment.toolchain()?;
				let preset = planned.check.preset.as_deref()?;
				let (_, component) = *PROGRAM_LIST.iter().find(|(known, _)| *known == preset)?;
				let directory = self
					.run
					.opened
					.workspace
					.root
					.join(&planned.check.directory);
				let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
				encoder.push_text(toolchain);
				encoder.push_text(component);
				Some(Asked {
					component,
					directory,
					env_list: caller_list(self.run, &[]),
					key: encoder.key(),
					name: &planned.check.name,
				})
			})
			.collect()
	}

	fn has_component<'call>(&'call self, asked: &'call Asked<'call>) -> LocalFuture<'call, bool> {
		Box::pin(async move {
			let store = self.run.opened.store.clone();
			let now = self.run.session.clock().now();
			let key = asked.key;
			let known = on_thread(move || store.store().value(&key, now)).await;
			if matches!(known, Ok(Ok(Some(_)))) {
				return true;
			}
			let request = ToolchainRequest {
				directory: &asked.directory,
				env_list: &asked.env_list,
			};
			let lane = self.lane(&[]);
			if lacking_component(request, &lane, asked.component).await {
				if self.run.opened.is_offline || !request.names(asked.component) {
					return false;
				}
				let told_map = [(LANE, format!("installing {name}", name = asked.component))];
				let end = self.installed(request, &told_map).await;
				if end != ToolchainEnd::Installed
					|| lacking_component(request, &lane, asked.component).await
				{
					return false;
				}
			}
			let kept = self.run.opened.store.clone();
			drop(on_thread(move || kept.store().put_value(&key, &[])).await);
			true
		})
	}

	pub(crate) fn install(&self) -> LocalFuture<'_, (RefusedMap, bool)> {
		Box::pin(async move {
			let mut refused_map = RefusedMap::new();
			let mut has_installed = false;
			for (folder, name) in self.absent_set() {
				let end = if self.run.opened.is_offline {
					ToolchainEnd::Refused("--offline is given".to_owned())
				} else {
					let directory = self.run.opened.workspace.root.join(&folder);
					let env_list = caller_list(self.run, &[]);
					let told_map = [(LANE, format!("installing toolchain {name}"))];
					let request = ToolchainRequest {
						directory: &directory,
						env_list: &env_list,
					};
					self.installed(request, &told_map).await
				};
				match end {
					ToolchainEnd::Installed => has_installed = true,
					ToolchainEnd::Refused(cause) => {
						self.run.tell_error(&Warning {
							help: Some(format!("rustup toolchain install {name}")),
							..Warning::new(format!("toolchain {name} is not installed: {cause}"))
						});
						refused_map.extend(self.waiting_list(&name));
					}
					ToolchainEnd::Stopped => break,
				}
			}
			(refused_map, has_installed)
		})
	}

	fn installed<'call>(
		&'call self,
		request: ToolchainRequest<'call>,
		told_map: &'call [(&'call str, String)],
	) -> LocalFuture<'call, ToolchainEnd> {
		Box::pin(async move {
			let waiter = Waiter {
				cancelled: &|| self.run.session.proceed().is_err(),
				clock: self.run.session.clock(),
			};
			let path = toolchain_lock(self.run.opened.store.store());
			let _one_at_a_time: io::Result<_> = locked(&path, &waiter, WAIT_LIMIT).await;
			installed_toolchain(request, &self.lane(told_map)).await
		})
	}

	pub(crate) fn lacking(&self) -> LocalFuture<'_, RefusedMap> {
		Box::pin(async move {
			let mut refused_map = RefusedMap::new();
			for asked in self.asked_list() {
				if self.has_component(&asked).await {
					continue;
				}
				let component = asked.component;
				self.run.tell_error(&Warning {
					help: Some(format!("rustup component add {component}")),
					..Warning::new(format!("the toolchain has no {component}"))
				});
				drop(refused_map.insert(asked.name.to_owned(), format!("no {component}")));
			}
			refused_map
		})
	}

	const fn lane<'call>(
		&'call self,
		told_map: &'call [(&'call str, String)],
	) -> PrepareLane<'call> {
		PrepareLane {
			run: self.run,
			told_map,
		}
	}

	fn waiting_list(&self, name: &str) -> Vec<(String, String)> {
		open_list(self.run)
			.filter(|(_, ready)| ready.environment.absent_toolchain() == Some(name))
			.map(|(planned, _)| (planned.check.name.clone(), format!("no toolchain {name}")))
			.collect()
	}
}

fn open_list<'run>(
	run: &'run CheckRun<'_>,
) -> impl Iterator<Item = (&'run Arc<PlannedCheck>, &'run ReadyCheck)> {
	run.opened
		.check_list
		.iter()
		.filter_map(|planned| match &planned.state {
			PlanState::Ready(ready) if !ready.run_list.is_empty() => Some((planned, &**ready)),
			PlanState::Blocked(_) | PlanState::Ready(_) | PlanState::Skipped(_) => None,
		})
		.filter(|(planned, _)| !matches!(planned.check.kind, Kind::Policy(_)))
}
