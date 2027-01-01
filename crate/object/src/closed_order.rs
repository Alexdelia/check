use crate::number::index;
use crate::reference::{ReferenceTable, ReferenceTarget};

struct Waiting {
	count_list: Vec<usize>,
	end_list: Vec<usize>,
	user: Vec<usize>,
}

pub(crate) fn closed_order(table: &ReferenceTable, is_met_later_list: &[bool]) -> Vec<usize> {
	let mut waiting = waiting(table, is_met_later_list);
	let mut order: Vec<usize> = waiting
		.count_list
		.iter()
		.enumerate()
		.filter(|(_, count)| **count == 0)
		.map(|(atom, _)| atom)
		.collect();
	let mut next = 0;
	while let Some(atom) = order.get(next).copied() {
		next = next.saturating_add(1);
		let start = waiting.end_list.get(atom).copied().unwrap_or(0);
		let end = waiting
			.end_list
			.get(atom.saturating_add(1))
			.copied()
			.unwrap_or(0);
		for waiting_atom in waiting.user.get(start..end).unwrap_or(&[]) {
			if let Some(count) = waiting.count_list.get_mut(*waiting_atom) {
				*count = count.saturating_sub(1);
				if *count == 0 {
					order.push(*waiting_atom);
				}
			}
		}
	}
	order
}

fn local_target_list(table: &ReferenceTable, atom: usize) -> impl Iterator<Item = usize> {
	table
		.list(atom)
		.iter()
		.filter_map(move |reference| match reference.target {
			ReferenceTarget::Atom(target) => Some(index(target)).filter(|found| *found != atom),
			ReferenceTarget::Absolute(_)
			| ReferenceTarget::Name(_)
			| ReferenceTarget::Uncounted
			| ReferenceTarget::Unread
			| ReferenceTarget::WeakName(_) => None,
		})
}

fn waiting(table: &ReferenceTable, is_met_later_list: &[bool]) -> Waiting {
	let mut end_list = vec![0_usize; is_met_later_list.len().saturating_add(1)];
	let mut count_list = Vec::with_capacity(is_met_later_list.len());
	for (atom, is_met_later) in is_met_later_list.iter().enumerate() {
		let has_name = table.list(atom).iter().any(|reference| {
			matches!(
				reference.target,
				ReferenceTarget::Name(_) | ReferenceTarget::WeakName(_)
			)
		});
		let mut count = usize::from(has_name || *is_met_later);
		for target in local_target_list(table, atom) {
			count = count.saturating_add(1);
			if let Some(place) = end_list.get_mut(target) {
				*place = place.saturating_add(1);
			}
		}
		count_list.push(count);
	}
	let mut end = 0_usize;
	for place in &mut end_list {
		end = end.saturating_add(*place);
		*place = end;
	}
	let mut user = vec![0; end];
	for atom in 0..is_met_later_list.len() {
		for target in local_target_list(table, atom) {
			if let Some(place) = end_list.get_mut(target) {
				*place = place.saturating_sub(1);
				if let Some(found) = user.get_mut(*place) {
					*found = atom;
				}
			}
		}
	}
	Waiting {
		count_list,
		end_list,
		user,
	}
}
