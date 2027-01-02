use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use once::{Key, KeyEncoder};
use plan::ReadyCheck;
use rust::BuiltTree;
use trace::Access;
use verdict::VerdictStore;

use crate::cargo_folder::cargo_folder;
use crate::cargo_unit::CargoUnit;
use crate::check_job::CheckJob;
use crate::execution::Execution;

const COMPILED_DOMAIN: &str = "compiled source";
const IDLE_DOMAIN: &str = "idle source";
const MANIFEST: &str = "Cargo.toml";
const VERSION: u32 = 3;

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

	fn of(unit: &CargoUnit, input_set: &BTreeSet<PathBuf>, root: &Path) -> Self {
		let compiled_set = unit.with_shelf(|shelf| shelf.path_set(Access::Read));
		let package_list: Vec<PathBuf> = input_set
			.iter()
			.filter(|path| path.file_name().is_some_and(|name| name == MANIFEST))
			.filter_map(|path| path.parent())
			.map(Path::to_path_buf)
			.collect();
		let idle_set = BuiltTree {
			built_set: &compiled_set,
			input_set,
			package_list: &package_list,
			root,
		}
		.idle_set();
		Self {
			compiled_set,
			idle_set,
		}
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
		let Some(unit) = CargoUnit::of(job, execution, target_dir).await else {
			return;
		};
		let input_set = job.ready.input_set.clone();
		let root = execution.admission.place.root.clone();
		let store = job.run.opened.store.clone();
		let ready = job.ready.clone();
		let kept = on_thread(move || {
			let source = CompiledSource::of(&unit, &input_set, &root);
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
