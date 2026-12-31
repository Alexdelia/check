use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::ModuleOutline;
use crate::module_place::PlacedFile;

pub trait SourceTree {
	fn holds_file(&self, path: &Path) -> bool;

	fn holds_folder(&self, path: &Path) -> bool;

	fn holds_ignored_file(&self, path: &Path) -> bool;

	fn outline(&self, path: &Path) -> Option<Rc<ModuleOutline>>;

	fn real_path(&self, path: &Path) -> PathBuf;
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReachedModule {
	pub path_set: BTreeSet<PathBuf>,
	pub refusing_set: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Default)]
struct Step {
	is_refused: bool,
	is_skipped: bool,
	next_list: Rc<[usize]>,
}

struct Node {
	file: PlacedFile,
	is_reached: bool,
	step: Option<Step>,
	way: usize,
}

struct Walk<'walk> {
	node_list: Vec<Node>,
	number_map: HashMap<PlacedFile, usize>,
	tree: &'walk dyn SourceTree,
	turn: usize,
	turn_list: Vec<usize>,
	way_map: HashMap<(PathBuf, PathBuf), usize>,
}

impl<'walk> Walk<'walk> {
	fn is_new_way(&mut self, way: usize) -> bool {
		self.turn_list.get_mut(way).is_some_and(|last_turn| {
			let is_new = *last_turn != self.turn;
			*last_turn = self.turn;
			is_new
		})
	}

	fn new(tree: &'walk dyn SourceTree) -> Self {
		Self {
			node_list: Vec::new(),
			number_map: HashMap::new(),
			tree,
			turn: 0,
			turn_list: Vec::new(),
			way_map: HashMap::new(),
		}
	}

	fn new_step(&mut self, file: &PlacedFile) -> Step {
		let Some(outline) = self.tree.outline(&file.path) else {
			return Step::default();
		};
		let mut is_refused = false;
		let mut next_list = Vec::new();
		for item in &outline.item_list {
			let module = file.place.found(item, self.tree);
			is_refused |= module.is_refused;
			for found in module.file_list {
				next_list.push(self.number(found));
			}
		}
		Step {
			is_refused,
			is_skipped: outline.is_skipped,
			next_list: next_list.into(),
		}
	}

	fn number(&mut self, found: PlacedFile) -> usize {
		let file = found.settled(self.tree);
		if let Some(known) = self.number_map.get(&file) {
			return *known;
		}
		let next_way = self.turn_list.len();
		let way = *self
			.way_map
			.entry((file.path.clone(), file.place.folder.clone()))
			.or_insert(next_way);
		if way == next_way {
			self.turn_list.push(0);
		}
		let number = self.node_list.len();
		let _: Option<usize> = self.number_map.insert(file.clone(), number);
		self.node_list.push(Node {
			file,
			is_reached: false,
			step: None,
			way,
		});
		number
	}

	fn reached(self) -> ReachedModule {
		let mut reached = ReachedModule::default();
		for node in self.node_list.into_iter().filter(|node| node.is_reached) {
			let step = node.step.unwrap_or_default();
			let path = node.file.path;
			if step.is_refused {
				let _: bool = reached.refusing_set.insert(path.clone());
			}
			if !step.is_skipped && self.tree.holds_file(&path) {
				let _: bool = reached.path_set.insert(path);
			}
		}
		reached
	}

	fn step(&mut self, number: usize) -> Option<Step> {
		let node = self.node_list.get(number)?;
		if let Some(known) = &node.step {
			return Some(known.clone());
		}
		let file = node.file.clone();
		let step = self.new_step(&file);
		self.node_list.get_mut(number)?.step = Some(step.clone());
		Some(step)
	}

	fn walk(&mut self, root: &Path) {
		self.turn = self.turn.saturating_add(1);
		let start = self.number(PlacedFile::root(root, self.tree));
		let mut waiting_list = vec![start];
		while let Some(number) = waiting_list.pop() {
			let way = self.node_list.get(number).map(|node| node.way);
			if !way.is_some_and(|known| self.is_new_way(known)) {
				continue;
			}
			let Some(step) = self.step(number) else {
				continue;
			};
			if step.is_skipped && number != start {
				continue;
			}
			if let Some(node) = self.node_list.get_mut(number) {
				node.is_reached = true;
			}
			waiting_list.extend(step.next_list.iter().rev());
		}
	}
}

pub fn reached_module<'root, I>(root_iterator: I, tree: &dyn SourceTree) -> ReachedModule
where
	I: IntoIterator<Item = &'root Path>,
{
	let mut walk = Walk::new(tree);
	for root in root_iterator {
		walk.walk(root);
	}
	walk.reached()
}
