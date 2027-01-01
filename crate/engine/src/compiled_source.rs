use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use once::{Key, KeyEncoder};
use plan::ReadyCheck;
use verdict::VerdictStore;

use crate::cargo_folder::cargo_folder;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::unkeyed_input::Build;

const COMPILED_DOMAIN: &str = "compiled source";
const IDLE_DOMAIN: &str = "idle source";
const VERSION: u32 = 2;

#[derive(Clone, Debug, Default)]
pub(crate) struct CompiledSource {
	pub compiled_set: BTreeSet<PathBuf>,
	pub idle_set: BTreeSet<PathBuf>,
}

impl CompiledSource {
	pub(crate) fn add(&mut self, other: Self) {
		self.compiled_set.extend(other.compiled_set);
		self.idle_set.extend(other.idle_set);
	}

	fn keep(&self, store: &VerdictStore, ready: &ReadyCheck) -> io::Result<()> {
		for unit in &ready.run_list {
			store.keep_path_set(&key(COMPILED_DOMAIN, &unit.key), &self.compiled_set)?;
			store.keep_path_set(&key(IDLE_DOMAIN, &unit.key), &self.idle_set)?;
		}
		Ok(())
	}

	pub(crate) fn recall(
		store: &VerdictStore,
		unit_list: impl Iterator<Item = Key>,
		now: Timestamp,
	) -> io::Result<Option<Self>> {
		let mut whole = Self::default();
		for unit in unit_list {
			let compiled = store.path_set(&key(COMPILED_DOMAIN, &unit), now)?;
			let idle = store.path_set(&key(IDLE_DOMAIN, &unit), now)?;
			let Some((compiled_set, idle_set)) = compiled.zip(idle) else {
				return Ok(None);
			};
			whole.add(Self {
				compiled_set,
				idle_set,
			});
		}
		Ok(Some(whole))
	}
}

fn key(domain: &str, unit: &Key) -> Key {
	let mut encoder = KeyEncoder::new(domain, VERSION);
	encoder.push_key(unit);
	encoder.key()
}

pub(crate) fn kept_compiled<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let check = &job.planned.check;
		let Some(target_dir) = execution
			.prepared
			.target_dir
			.clone()
			.filter(|_| cargo_folder(check).is_some())
		else {
			return;
		};
		let build = Build::new(job, execution, target_dir, true);
		let store = job.run.opened.store.clone();
		let ready = job.ready.clone();
		let kept = on_thread(move || {
			let source = build.compiled_source()?;
			source.keep(&store, &ready).map(|()| source)
		})
		.await
		.flatten();
		match kept {
			Ok(source) => drop(
				job.run
					.compiled
					.borrow_mut()
					.insert(check.name.clone(), source),
			),
			Err(error) => job.run.warn_cache(&error),
		}
	})
}
