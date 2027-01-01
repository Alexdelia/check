use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use setting::ROOT_PLACEHOLDER;
use shell::ShellEnv;

use crate::latest::Latest;
use crate::moved_value::MovedValue;
use crate::variable_name::{HOME, is_barred};
use crate::variable_part::{part_name, value_text};

static LATEST: Latest<ShellBase> = Latest::new();

#[derive(Default, Eq, PartialEq)]
pub(crate) struct ShellBase {
	pub env: ShellEnv,
	pub given: ShellEnv,
	pub part_map: BTreeMap<String, String>,
	pub root: PathBuf,
}

impl ShellBase {
	fn new(given: &ShellEnv, root: &Path) -> Self {
		let env = ShellEnv {
			path_list: given
				.path_list
				.iter()
				.filter(|folder| folder.is_absolute())
				.cloned()
				.collect(),
			variable_map: given
				.variable_map
				.iter()
				.filter(|(name, _)| *name != HOME && !is_barred(name))
				.map(|(name, value)| (name.clone(), value.clone()))
				.collect(),
			..ShellEnv::default()
		};
		let moved = MovedValue::new(&env.variable_map, root, Path::new(ROOT_PLACEHOLDER));
		let part_map = moved
			.iter()
			.map(|(name, value)| (part_name(name), value_text(value)))
			.collect();
		Self {
			env,
			given: given.clone(),
			part_map,
			root: root.to_path_buf(),
		}
	}

	pub(crate) fn shared(given: &ShellEnv, root: &Path) -> Arc<Self> {
		LATEST.or_new(
			|known| known.root == root && known.given == *given,
			|| Self::new(given, root),
		)
	}
}
