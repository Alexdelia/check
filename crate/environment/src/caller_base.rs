use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::Arc;

use crate::Caller;
use crate::latest::Latest;
use crate::own_home::own_home;
use crate::tool_folder::tool_folder_map;
use crate::withheld::{is_told, named_list};

static LATEST: Latest<CallerBase> = Latest::new();

#[derive(Default, Eq, PartialEq)]
pub(crate) struct CallerBase {
	pub caller: Caller,
	pub folder_list: Vec<PathBuf>,
	pub home: Option<PathBuf>,
	pub told_set: BTreeSet<String>,
	pub tool_folder_map: BTreeMap<OsString, OsString>,
}

impl CallerBase {
	fn new(caller: &Caller) -> Self {
		Self {
			caller: caller.clone(),
			folder_list: [caller.search_path(), caller.terminal_folder_list.clone()].concat(),
			home: own_home(caller),
			told_set: caller
				.variable_map
				.keys()
				.filter_map(|name| name.to_str())
				.filter(|name| is_told(name))
				.map(str::to_owned)
				.collect(),
			tool_folder_map: tool_folder_map(caller),
		}
	}

	pub(crate) fn shared(caller: &Caller) -> Arc<Self> {
		LATEST.or_new(|known| known.caller == *caller, || Self::new(caller))
	}

	pub(crate) fn withheld_list(
		&self,
		given_map: &BTreeMap<OsString, OsString>,
		text: &str,
	) -> Vec<String> {
		named_list(text, |word| {
			self.told_set.contains(word) && !given_map.contains_key(OsStr::new(word))
		})
	}
}
