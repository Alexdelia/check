use std::cell::RefCell;
use std::collections::BTreeMap;

use globset::{Glob, GlobSet, GlobSetBuilder};

#[derive(Debug, Default)]
pub(crate) struct GlobCache {
	set_map: RefCell<BTreeMap<Vec<String>, GlobSet>>,
}

impl GlobCache {
	pub(crate) fn set<'glob>(
		&self,
		glob_list: impl Iterator<Item = &'glob Glob> + Clone,
	) -> Result<GlobSet, String> {
		let key: Vec<String> = glob_list
			.clone()
			.map(|glob| glob.glob().to_owned())
			.collect();
		if let Some(known) = self.set_map.borrow().get(&key) {
			return Ok(known.clone());
		}
		let mut builder = GlobSetBuilder::new();
		for glob in glob_list {
			let _: &mut _ = builder.add(glob.clone());
		}
		let set = builder.build().map_err(|error| error.to_string())?;
		drop(self.set_map.borrow_mut().insert(key, set.clone()));
		Ok(set)
	}
}
