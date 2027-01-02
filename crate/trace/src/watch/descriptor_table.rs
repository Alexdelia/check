use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use listener::share_descriptors;

type DescriptorTable = BTreeMap<OsString, PathBuf>;

pub(crate) fn have_the_same_descriptors(one: u32, other: u32) -> bool {
	share_descriptors(one, other)
		.unwrap_or_else(|_| descriptor_table(one) == descriptor_table(other))
}

pub(crate) fn descriptor_table(process: u32) -> DescriptorTable {
	fs::read_dir(format!("/proc/{process}/fd"))
		.into_iter()
		.flatten()
		.filter_map(|entry| {
			let found = entry.ok()?;
			let target = fs::read_link(found.path()).unwrap_or_default();
			Some((found.file_name(), target))
		})
		.collect()
}
