use std::collections::BTreeMap;
use std::fs;
use std::future::poll_fn;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::task::Poll;
use std::thread;

use capture::LocalFuture;
use once::Key;

use crate::object_hash::{ObjectHash, memo_name};
use crate::test_end::{Halted, broken};
use crate::{TestEnd, TestMemory};

pub(crate) type ObjectHashMap = BTreeMap<PathBuf, ObjectHash>;

#[derive(Debug)]
struct Unknown<'path> {
	memo: Key,
	path: &'path Path,
}

pub(crate) fn object_hash_map<'run>(
	path_list: &'run [PathBuf],
	memory: &'run dyn TestMemory,
) -> LocalFuture<'run, Halted<ObjectHashMap>> {
	Box::pin(async move {
		let (mut hash_map, unknown_list) = known_hash_map(path_list, memory)?;
		for batch in unknown_list.chunks(worker_count()) {
			for (unknown, hashed) in batch.iter().zip(hashed_batch(batch)) {
				let hash = hashed.map_err(|error| unreadable(unknown.path, &error))?;
				let _: Option<()> = memory.set_memo(&unknown.memo, &hash.to_memo()).ok();
				let _: Option<ObjectHash> = hash_map.insert(unknown.path.to_path_buf(), hash);
			}
			give_way().await;
		}
		Ok(hash_map)
	})
}

fn give_way() -> LocalFuture<'static, ()> {
	let mut has_waited = false;
	Box::pin(poll_fn(move |context| {
		if has_waited {
			return Poll::Ready(());
		}
		has_waited = true;
		context.waker().wake_by_ref();
		Poll::Pending
	}))
}

fn hashed_batch(batch: &[Unknown<'_>]) -> Vec<io::Result<ObjectHash>> {
	let mut slot_list: Vec<Option<io::Result<ObjectHash>>> = batch.iter().map(|_| None).collect();
	thread::scope(|scope| {
		for (unknown, slot) in batch.iter().zip(&mut slot_list) {
			drop(scope.spawn(|| *slot = Some(ObjectHash::of_file(unknown.path))));
		}
	});
	slot_list.into_iter().flatten().collect()
}

fn known_hash_map<'path>(
	path_list: &'path [PathBuf],
	memory: &dyn TestMemory,
) -> Halted<(ObjectHashMap, Vec<Unknown<'path>>)> {
	let mut hash_map = ObjectHashMap::new();
	let mut unknown_list = Vec::new();
	for path in path_list {
		let metadata = fs::metadata(path).map_err(|error| unreadable(path, &error))?;
		let memo = memo_name(path, &metadata);
		let known = memory
			.memo(&memo)
			.as_deref()
			.and_then(ObjectHash::from_memo);
		match known {
			Some(hash) => {
				let _: Option<ObjectHash> = hash_map.insert(path.clone(), hash);
			}
			None => unknown_list.push(Unknown { memo, path }),
		}
	}
	Ok((hash_map, unknown_list))
}

fn unreadable(path: &Path, error: &io::Error) -> Box<TestEnd> {
	broken(
		format!(
			"cannot read the test binary {path}: {error}",
			path = path.display()
		),
		"",
	)
}

fn worker_count() -> usize {
	thread::available_parallelism().map_or(1, NonZeroUsize::get)
}
