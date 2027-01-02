use std::collections::HashMap;
use std::mem;
use std::sync::Arc;

use crate::part_log::CountWay;
use crate::watch::family::Family;
use crate::watch::finding::Finding;
use crate::watch::part_arena::PartId;
use crate::watch::part_call::PartCall;

const MOST: usize = 50_000;

#[derive(Debug, Default)]
pub(crate) struct LookMemo(HashMap<usize, Repeated>);

#[derive(Debug)]
struct Repeated {
	count: u32,
	finding_list: Arc<[Finding]>,
	part: PartId,
	way: CountWay,
}

impl LookMemo {
	pub(crate) fn has_counted(
		&mut self,
		call: &PartCall,
		part: PartId,
		family: &mut Family,
	) -> bool {
		if !call.is_repeated {
			return false;
		}
		let place = call.finding_list.as_ptr().addr();
		if let Some(known) = self.0.get_mut(&place)
			&& known.part == part
		{
			known.count = known.count.saturating_add(1);
			return true;
		}
		if self.0.len() >= MOST {
			self.tell(family);
		}
		let first = Repeated {
			count: 0,
			finding_list: Arc::clone(&call.finding_list),
			part,
			way: call.way,
		};
		if let Some(known) = self.0.insert(place, first) {
			known.tell(family);
		}
		false
	}

	pub(crate) fn tell(&mut self, family: &mut Family) {
		for known in mem::take(&mut self.0).into_values() {
			known.tell(family);
		}
	}
}

impl Repeated {
	fn tell(&self, family: &mut Family) {
		if self.count == 0 {
			return;
		}
		let log = family.log(self.part);
		for finding in self.finding_list.iter() {
			if let Finding::Counted(path) = finding {
				log.count(path, self.way, self.count);
			}
		}
	}
}
