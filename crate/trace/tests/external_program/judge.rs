use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use trace::{Access, Trace, Unseen};

use crate::disk_state::DiskState;
use crate::project::Project;

const NAMED_BY_CHANCE_LIST: [&str; 3] = ["/tmp_obj_", "/rmeta", "/rustc"];
const PROJECT: &str = "TOP/project";

#[derive(Debug)]
struct Used {
	access_map: BTreeMap<PathBuf, Access>,
	created_set: BTreeSet<PathBuf>,
	modified_set: BTreeSet<PathBuf>,
	unseen_list: Vec<Unseen>,
	written_set: BTreeSet<PathBuf>,
}

impl Used {
	fn of(trace: Trace, project: &Project) -> Self {
		let named = |given: PathBuf| {
			let path = real_name(&given);
			path.strip_prefix(project.path("").parent().unwrap())
				.map_or_else(|_| path.clone(), |inside| Path::new("TOP").join(inside))
		};
		let counts = |path: &PathBuf| {
			let text = path.display().to_string();
			!NAMED_BY_CHANCE_LIST.iter().any(|part| text.contains(part))
		};
		let every = |set: BTreeSet<PathBuf>| set.into_iter().map(named).filter(counts).collect();
		let mut access_map = BTreeMap::new();
		for (path, access) in trace.access_map {
			let name = named(path);
			let known = access_map.get(&name).copied();
			if counts(&name) && strength(known) < strength(Some(access)) {
				let _weaker: Option<Access> = access_map.insert(name, access);
			}
		}
		Self {
			access_map,
			created_set: every(trace.created_set),
			modified_set: every(trace.modified_set),
			unseen_list: trace.unseen_list,
			written_set: every(trace.written_set),
		}
	}
}

pub(crate) fn assert_nothing_missed(setup: &str, script: &str) {
	if let Some(missed) = missed(setup, script) {
		panic!("{script}\n{missed}");
	}
}

fn real_name(path: &Path) -> PathBuf {
	let mut real = PathBuf::new();
	for step in path.components() {
		let folder = real.canonicalize().unwrap_or(real);
		real = match step {
			Component::ParentDir => folder.parent().unwrap_or(&folder).to_path_buf(),
			Component::CurDir
			| Component::Normal(_)
			| Component::Prefix(_)
			| Component::RootDir => folder.join(step),
		};
	}
	real
}

pub(crate) fn missed(setup: &str, script: &str) -> Option<String> {
	let project_list = Project::with_each_tracer();
	let mut before_run = DiskState::default();
	let mut touched_set = BTreeSet::new();
	let [old, new] = project_list.each_ref().map(|project| {
		assert!(project.passes(setup), "{setup}");
		let before = DiskState::of(project.top());
		let trace = project.trace(&["-c", script]);
		touched_set = before.difference(&DiskState::of(project.top()));
		before_run = before;
		Used::of(trace, project)
	});
	let weaker_list = weaker_list(&old, &new, &before_run, &touched_set);
	let is_touched = |path: &&PathBuf| touched_set.contains(*path);
	let is_right_claim =
		|path: &&PathBuf| new.created_set.contains(*path) && before_run.lacks(path);
	let unknown_list: Vec<_> = old
		.modified_set
		.difference(&new.modified_set)
		.filter(is_touched)
		.filter(|path| !is_right_claim(path))
		.collect();
	let unwritten_list: Vec<_> = old
		.written_set
		.difference(&new.written_set)
		.filter(is_touched)
		.filter(|path| !new.modified_set.contains(*path))
		.collect();
	let claimed_list: Vec<_> = new
		.created_set
		.difference(&old.created_set)
		.filter(|path| !is_right_claim(path))
		.collect();
	let is_same_unseen = old.unseen_list.len() == new.unseen_list.len();
	let is_same = weaker_list.is_empty()
		&& unknown_list.is_empty()
		&& unwritten_list.is_empty()
		&& claimed_list.is_empty()
		&& is_same_unseen;
	(!is_same).then(|| {
		format!(
			"weaker: {weaker_list:#?}\nmodified, not told: {unknown_list:#?}\nwritten, not told: {unwritten_list:#?}\nclaimed as created: {claimed_list:#?}\nunseen: {old:?} {new:?}",
			old = old.unseen_list,
			new = new.unseen_list
		)
	})
}

const fn strength(access: Option<Access>) -> u8 {
	match access {
		None => 0,
		Some(Access::Absent) => 1,
		Some(Access::Stat) => 2,
		Some(Access::Read) => 3,
		Some(Access::List) => 4,
	}
}

fn weaker_list<'used>(
	old: &'used Used,
	new: &Used,
	before_run: &DiskState,
	touched_set: &BTreeSet<PathBuf>,
) -> Vec<(&'used PathBuf, Access, Option<Access>)> {
	old.access_map
		.iter()
		.map(|(path, access)| (path, *access, new.access_map.get(path).copied()))
		.filter(|(path, access, found)| {
			let was_missing = before_run.lacks(path);
			let is_right = was_missing && *found == Some(Access::Absent);
			let is_own_work = new.written_set.contains(*path) && touched_set.contains(*path);
			let is_wrong_guess =
				(!was_missing && *access == Access::Absent && new.written_set.contains(*path))
					|| (is_own_work && !old.written_set.contains(*path));
			strength(*found) < strength(Some(*access))
				&& !is_right
				&& !is_wrong_guess
				&& !path
					.ancestors()
					.take_while(|above| *above != Path::new(PROJECT))
					.any(|above| new.modified_set.contains(above))
		})
		.collect()
}
