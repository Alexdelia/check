use std::fs;
use std::path::PathBuf;

use crate::place::Place;
use crate::plan::{IgnoredInput, Plan};
use crate::trouble::{Attempt, OnDisk as _};

const MADE_FOLDER: &str = "made";

impl IgnoredInput {
	pub(crate) fn first_content(&self, place: &Place) -> Attempt<Vec<u8>> {
		if let Some(text) = &self.text {
			return Ok(text.clone().into_bytes());
		}
		let path = self.kept_path(place);
		fs::read(&path).at("read", &path)
	}

	fn keep(&self, place: &Place) -> Attempt<()> {
		let from = place.repository().join(&self.path);
		let to = self.kept_path(place);
		if let Some(parent) = to.parent() {
			fs::create_dir_all(parent).at("make", parent)?;
		}
		let content = fs::read(&from).at("read", &from)?;
		fs::write(&to, content).at("write", &to)
	}

	fn kept_path(&self, place: &Place) -> PathBuf {
		place.root.join(MADE_FOLDER).join(&self.path)
	}

	fn write(&self, place: &Place) -> Attempt<()> {
		let path = place.repository().join(&self.path);
		if let Some(parent) = path.parent() {
			fs::create_dir_all(parent).at("make", parent)?;
		}
		fs::write(&path, self.first_content(place)?).at("write", &path)
	}
}

pub(crate) fn made_kept(plan: &Plan, place: &Place) -> Attempt<()> {
	plan.ignored
		.iter()
		.filter(|input| input.text.is_none())
		.try_for_each(|input| input.keep(place))
}

pub(crate) fn named_written(plan: &Plan, place: &Place) -> Attempt<()> {
	plan.ignored
		.iter()
		.filter(|input| input.text.is_some())
		.try_for_each(|input| input.write(place))
}

pub(crate) fn restored(plan: &Plan, place: &Place) -> Attempt<()> {
	plan.ignored.iter().try_for_each(|input| input.write(place))
}
