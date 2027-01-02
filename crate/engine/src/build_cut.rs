use std::path::PathBuf;
use std::sync::Arc;

use rust::is_compile;
use setting::{Check, Kind};
use trace::Cut;

use crate::cargo_folder::cargo_folder;

const BUILD: &str = "build";
const MEMBER: &str = "member";

pub(crate) struct BuildCut {
	label: Option<&'static str>,
	target_dir: PathBuf,
}

impl BuildCut {
	pub(crate) fn new(check: &Check, target_dir: PathBuf) -> Option<Self> {
		let _: &str = cargo_folder(check)?;
		Some(Self {
			label: matches!(check.kind, Kind::Test(_)).then_some(BUILD),
			target_dir,
		})
	}

	pub(crate) fn of(&self, label: &str) -> Option<Cut> {
		let is_wanted = self.label.map_or(label != MEMBER, |wanted| wanted == label);
		let target_dir = self.target_dir.clone();
		is_wanted.then(|| Cut {
			document_folder: None,
			start_rule: Some(Arc::new(move |start| {
				is_compile(start.argument_list, &target_dir)
			})),
		})
	}
}
