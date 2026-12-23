use std::collections::HashMap;

use crate::action::Action;
use crate::byte_path::{is_absolute, joined};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Deed {
	pub action: Action,
	pub line: u64,
}

#[derive(Debug, Default)]
struct WorkingFolder {
	current: Vec<u8>,
	heir_list: Vec<(usize, Vec<u8>)>,
	is_born: bool,
	waiting_list: Vec<Deed>,
}

#[derive(Debug, Default)]
pub(crate) struct ProcessTable {
	folder_list: Vec<WorkingFolder>,
	slot_map: HashMap<u32, usize>,
}

impl ProcessTable {
	pub(crate) fn born(&mut self, parent: u32, child: u32, shares_folder: bool) -> Vec<Deed> {
		let parent_slot = self.slot(parent);
		let folder = self.current(parent_slot).to_vec();
		let known = self
			.slot_map
			.get(&child)
			.copied()
			.filter(|slot| self.folder_list.get(*slot).is_some_and(|own| !own.is_born));
		if shares_folder {
			let _: Option<usize> = self.slot_map.insert(child, parent_slot);
		}
		let child_slot = match known {
			Some(slot) => slot,
			None if shares_folder => return Vec::new(),
			None => self.new_slot(child),
		};
		if let Some(own) = self.folder_list.get_mut(child_slot) {
			own.is_born = true;
		}
		self.start(child_slot, parent_slot, folder)
	}

	fn current(&self, slot: usize) -> &[u8] {
		self.folder_list
			.get(slot)
			.map_or(&[], |folder| folder.current.as_slice())
	}

	pub(crate) fn enter(&mut self, process: u32, path: &[u8]) {
		let slot = self.slot(process);
		if let Some(folder) = self.folder_list.get_mut(slot) {
			folder.current = joined(&folder.current, path);
		}
	}

	pub(crate) const fn is_empty(&self) -> bool {
		self.folder_list.is_empty()
	}

	fn new_slot(&mut self, process: u32) -> usize {
		let slot = self.folder_list.len();
		self.folder_list.push(WorkingFolder::default());
		let _: Option<usize> = self.slot_map.insert(process, slot);
		slot
	}

	pub(crate) fn refresh(&mut self, process: u32, path: &[u8]) -> Vec<Deed> {
		let slot = self.slot(process);
		let Some(folder) = self.folder_list.get_mut(slot) else {
			return Vec::new();
		};
		if folder.current == path {
			return Vec::new();
		}
		if folder.current.is_empty() {
			return self.release(slot, path);
		}
		path.clone_into(&mut folder.current);
		Vec::new()
	}

	fn release(&mut self, first_slot: usize, first_folder: &[u8]) -> Vec<Deed> {
		let mut deed_list = Vec::new();
		let mut next_list = vec![(first_slot, first_folder.to_vec())];
		while let Some((slot, start)) = next_list.pop() {
			let Some(folder) = self.folder_list.get_mut(slot) else {
				continue;
			};
			folder.current = joined(&start, &folder.current);
			deed_list.extend(folder.waiting_list.drain(..).map(|deed| Deed {
				action: deed.action.within(&start),
				line: deed.line,
			}));
			next_list.extend(
				folder
					.heir_list
					.drain(..)
					.map(|(heir, prefix)| (heir, joined(&start, &prefix))),
			);
		}
		deed_list
	}

	pub(crate) fn resolve(&mut self, process: u32, deed: Deed) -> Option<Deed> {
		if deed.action.is_absolute() {
			return Some(deed);
		}
		let slot = self.slot(process);
		let folder = self.folder_list.get_mut(slot)?;
		let placed = Deed {
			action: deed.action.within(&folder.current),
			line: deed.line,
		};
		if placed.action.is_absolute() {
			return Some(placed);
		}
		folder.waiting_list.push(placed);
		None
	}

	fn slot(&mut self, process: u32) -> usize {
		self.slot_map
			.get(&process)
			.copied()
			.unwrap_or_else(|| self.new_slot(process))
	}

	fn start(&mut self, slot: usize, parent_slot: usize, folder: Vec<u8>) -> Vec<Deed> {
		if is_absolute(&folder) {
			return self.release(slot, &folder);
		}
		if let Some(parent) = self.folder_list.get_mut(parent_slot) {
			parent.heir_list.push((slot, folder));
		}
		Vec::new()
	}

	pub(crate) fn start_first(&mut self, process: u32, folder: &[u8]) {
		let slot = self.new_slot(process);
		if let Some(first) = self.folder_list.get_mut(slot) {
			first.is_born = true;
			folder.clone_into(&mut first.current);
		}
	}

	pub(crate) fn unplaced(&self) -> Option<&Deed> {
		self.folder_list
			.iter()
			.find_map(|folder| folder.waiting_list.first())
	}
}
