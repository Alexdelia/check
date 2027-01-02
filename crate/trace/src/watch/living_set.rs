use std::collections::BTreeMap;
use std::fs;

use launcher::ProcessRow;

#[derive(Clone, Debug, Default)]
pub(crate) struct LivingSet(BTreeMap<u32, u64>);

impl LivingSet {
	pub(crate) fn holds(&self, number: u32, start: u64) -> bool {
		self.0.get(&number) == Some(&start)
	}

	pub(crate) fn now() -> Self {
		let living_map = ProcessRow::all()
			.into_iter()
			.filter(|row| !row.has_ended || has_other_thread(row.number))
			.map(|row| (row.number, row.start))
			.collect();
		Self(living_map)
	}
}

fn has_other_thread(process: u32) -> bool {
	fs::read_dir(format!("/proc/{process}/task")).is_ok_and(|thread_list| thread_list.count() > 1)
}
