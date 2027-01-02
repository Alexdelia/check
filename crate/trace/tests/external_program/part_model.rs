use std::collections::BTreeMap;
use std::iter::Peekable;
use std::str::Chars;

const IS_ORPHANED: [char; 2] = ['D', 'K'];
const STARTS_A_PROGRAM: [char; 4] = ['P', 'V', 'X', 'Y'];
const STAYS_THE_PROCESS: [char; 3] = ['T', 'X', 'Y'];

pub(crate) type CountMap = BTreeMap<char, u32>;

#[derive(Debug)]
pub(crate) struct ModelPart {
	pub count_map: CountMap,
	pub is_apart: bool,
	pub parent: Option<usize>,
	pub process: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Model {
	pub has_document: bool,
	pub orphan_count: u32,
	pub part_list: Vec<ModelPart>,
	pub process_count: usize,
	pub shared_map: CountMap,
	pub unknown_orphan_set: u32,
}

#[derive(Clone, Copy, Debug)]
struct Process {
	number: usize,
	part: usize,
}

impl Model {
	fn add(&mut self, parent: Option<usize>, process: usize, is_apart: bool) -> usize {
		let at = self.part_list.len();
		self.part_list.push(ModelPart {
			count_map: CountMap::new(),
			is_apart,
			parent,
			process,
		});
		at
	}

	fn child(&mut self, parent: Process, is_orphan: bool) -> Process {
		self.process_count = self.process_count.saturating_add(1);
		let number = self.process_count;
		let is_unknown = is_orphan && (self.unknown_orphan_set >> self.orphan_count) & 1 == 1;
		self.orphan_count = self.orphan_count.saturating_add(u32::from(is_orphan));
		let above = (!is_unknown).then_some(parent.part);
		let part = self.add(above, number, false);
		Process { number, part }
	}

	fn cut(&mut self, process: Process) -> Process {
		if !self.has_document {
			return process;
		}
		self.part_list[process.part].is_apart = true;
		let parent = self.part_list[process.part].parent;
		let part = self.add(parent, process.number, true);
		Process { part, ..process }
	}

	fn home(&self, part: usize) -> Option<usize> {
		let known = &self.part_list[part];
		if known.is_apart {
			Some(part)
		} else {
			self.home(known.parent?)
		}
	}

	pub(crate) fn of(program: &str, has_document: bool, unknown_orphan_set: u32) -> Self {
		let mut model = Self {
			has_document,
			unknown_orphan_set,
			..Self::default()
		};
		let part = model.add(None, 0, true);
		let first = Process { number: 0, part };
		let _end = model.run(&mut program.chars().peekable(), first);
		model.settle();
		model
	}

	fn run(&mut self, rest: &mut Peekable<Chars<'_>>, first: Process) -> Process {
		let mut process = first;
		while let Some(step) = rest.next_if(|step| *step != ')') {
			match step {
				'a'..='z' | 'L' => {
					add_count(&mut self.part_list[process.part].count_map, step, 1);
				}
				'!' | '~' => process = self.cut(process),
				'#' | '^' | 'S' => {}
				way => {
					assert_eq!(rest.next(), Some('('));
					process = self.run_group(way, rest, process);
					assert_eq!(rest.next(), Some(')'));
				}
			}
		}
		process
	}

	fn run_group(
		&mut self,
		way: char,
		rest: &mut Peekable<Chars<'_>>,
		process: Process,
	) -> Process {
		let mut runner = if STAYS_THE_PROCESS.contains(&way) {
			process
		} else {
			self.child(process, IS_ORPHANED.contains(&way))
		};
		if STARTS_A_PROGRAM.contains(&way) && rest.peek() == Some(&'#') {
			runner.part = self.add(Some(runner.part), runner.number, true);
		}
		let end = self.run(rest, runner);
		if STAYS_THE_PROCESS.contains(&way) {
			end
		} else {
			process
		}
	}

	fn settle(&mut self) {
		for at in 0..self.part_list.len() {
			let home = self.home(at);
			let above = self.part_list[at].parent;
			self.part_list[at].parent = above.and_then(|parent| self.home(parent));
			if home == Some(at) {
				continue;
			}
			for (name, count) in self.part_list[at].count_map.clone() {
				let map = match home {
					Some(known) => &mut self.part_list[known].count_map,
					None => &mut self.shared_map,
				};
				add_count(map, name, count);
			}
		}
	}
}

pub(crate) fn add_count(count_map: &mut CountMap, name: char, count: u32) {
	let known = count_map.entry(name).or_default();
	*known = known.saturating_add(count);
}
