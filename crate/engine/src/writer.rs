use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use trace::Trace;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Writer {
	pub foreign_set: BTreeSet<PathBuf>,
	pub is_settled: bool,
	pub lost_set: BTreeSet<PathBuf>,
	pub own_set: BTreeSet<PathBuf>,
	pub replaced_set: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Suspicion {
	pub before: BTreeSet<PathBuf>,
	pub now: BTreeSet<PathBuf>,
	pub path_set: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug)]
pub(crate) enum Witness {
	Nobody,
	OwnPlace,
	Trace {
		is_whole: bool,
		root: PathBuf,
		trace: Arc<Trace>,
	},
}

impl Suspicion {
	fn is_repeated(&self, path: &PathBuf) -> bool {
		self.before.contains(path) && self.now.contains(path)
	}
}

impl Witness {
	pub(crate) fn writer(&self, suspicion: &Suspicion) -> Writer {
		match self {
			Self::Nobody => Writer::default(),
			Self::OwnPlace => Writer {
				is_settled: true,
				own_set: suspicion.path_set.clone(),
				replaced_set: suspicion.path_set.clone(),
				..Writer::default()
			},
			Self::Trace {
				is_whole,
				root,
				trace,
			} => watched_writer(root, trace, *is_whole, suspicion),
		}
	}
}

impl Writer {
	pub(crate) fn beside(mut self, known: &Self) -> Self {
		self.own_set.extend(known.own_set.iter().cloned());
		self.replaced_set.extend(known.replaced_set.iter().cloned());
		self.lost_set.extend(known.lost_set.iter().cloned());
		self.foreign_set.extend(known.foreign_set.iter().cloned());
		self.foreign_set
			.retain(|path| !self.own_set.contains(path) && !self.lost_set.contains(path));
		self
	}

	pub(crate) fn unknown_set<'path, L>(&self, path_list: L) -> BTreeSet<PathBuf>
	where
		L: IntoIterator<Item = &'path PathBuf>,
	{
		path_list
			.into_iter()
			.filter(|path| {
				![&self.own_set, &self.foreign_set, &self.lost_set]
					.iter()
					.any(|known| known.contains(*path))
			})
			.cloned()
			.collect()
	}
}

pub(crate) fn inside_set<'path, L>(root: &Path, path_list: L) -> BTreeSet<PathBuf>
where
	L: IntoIterator<Item = &'path PathBuf>,
{
	let real_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
	let inside = |path: &Path| {
		path.strip_prefix(root)
			.or_else(|_| path.strip_prefix(&real_root))
			.ok()
			.map(Path::to_path_buf)
	};
	path_list
		.into_iter()
		.filter(|path| inside(path).is_some())
		.flat_map(|path| {
			let real = fs::canonicalize(path).ok();
			[inside(path), real.and_then(|found| inside(&found))]
		})
		.flatten()
		.collect()
}

fn watched_writer(root: &Path, trace: &Trace, is_whole: bool, suspicion: &Suspicion) -> Writer {
	if suspicion.path_set.is_empty() {
		return Writer {
			is_settled: true,
			..Writer::default()
		};
	}
	let written_set = inside_set(root, &trace.written_set);
	let replaced_set = inside_set(root, &trace.replaced_set);
	let seen_set = inside_set(root, trace.access_map.keys());
	let (own_set, unwritten_set): (BTreeSet<PathBuf>, BTreeSet<PathBuf>) = suspicion
		.path_set
		.iter()
		.cloned()
		.partition(|path| written_set.contains(path));
	let is_gone = |path: &PathBuf| fs::symlink_metadata(root.join(path)).is_err();
	let (lost_set, still_set): (BTreeSet<PathBuf>, BTreeSet<PathBuf>) =
		unwritten_set.into_iter().partition(|path| {
			suspicion.before.contains(path) && seen_set.contains(path) && is_gone(path)
		});
	let is_foreign = |path: &PathBuf| {
		is_whole
			&& trace.unseen_list.is_empty()
			&& !suspicion.is_repeated(path)
			&& !seen_set.contains(path)
			&& !path.ancestors().any(|folder| written_set.contains(folder))
	};
	Writer {
		foreign_set: still_set.into_iter().filter(is_foreign).collect(),
		is_settled: true,
		lost_set,
		replaced_set: own_set.intersection(&replaced_set).cloned().collect(),
		own_set,
	}
}
