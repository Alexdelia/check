use std::collections::BTreeMap;

use object::{Digest, Encoder};

use crate::Undecided;
use crate::atom_graph::{AtomGraph, Edge};
use crate::fold::Fold;
use crate::number::small;

const INNER_TAG: u8 = 2;
const MOST_ROUND: usize = 64;

struct Ring {
	color_list: Vec<Digest>,
	encoder: Encoder,
	inner_list: Vec<Vec<usize>>,
}

impl Ring {
	fn count(&self) -> usize {
		let mut sorted = self.color_list.clone();
		sorted.sort_unstable();
		sorted.dedup();
		sorted.len()
	}

	fn next_color_list(&mut self) -> Vec<Digest> {
		let mut found = Vec::with_capacity(self.color_list.len());
		for (color, inner) in self.color_list.iter().zip(&self.inner_list) {
			self.encoder.restart("ring step");
			self.encoder.push_digest(*color);
			for target in inner {
				let seen = self.color_list.get(*target).copied();
				self.encoder.push_digest(seen.unwrap_or_default());
			}
			found.push(self.encoder.digest());
		}
		found
	}

	fn settle(&mut self) -> bool {
		let mut count = self.count();
		for _ in 0..MOST_ROUND {
			if count == self.color_list.len() {
				return true;
			}
			self.color_list = self.next_color_list();
			let next = self.count();
			if next == count {
				return true;
			}
			count = next;
		}
		false
	}

	fn tell_place(&mut self) {
		for (place, color) in self.color_list.iter_mut().enumerate() {
			self.encoder.restart("ring place");
			self.encoder.push_digest(*color);
			self.encoder.push_count(place);
			*color = self.encoder.digest();
		}
	}
}

pub(crate) fn ring_digest_list(
	graph: &AtomGraph<'_>,
	fold: &Fold<'_, '_>,
	member_list: &[u32],
) -> Result<Vec<Digest>, Undecided> {
	let place_map: BTreeMap<u32, usize> = member_list
		.iter()
		.enumerate()
		.map(|(place, node)| (*node, place))
		.collect();
	let _: u32 = small(member_list.len())?;
	let mut ring = Ring {
		color_list: Vec::with_capacity(member_list.len()),
		encoder: Encoder::default(),
		inner_list: Vec::with_capacity(member_list.len()),
	};
	for node in member_list {
		let mut inner_list = Vec::new();
		ring.encoder.restart("ring");
		ring.encoder.push_digest(graph.own(*node));
		for edge in graph.edge_list(*node) {
			let place = match edge {
				Edge::Leaf(_) => None,
				Edge::Node(target) => place_map.get(&target),
			};
			if let Some(inner) = place {
				ring.encoder.push_tag(INNER_TAG);
				inner_list.push(*inner);
			} else {
				let (tag, digest) = fold.known(edge);
				ring.encoder.push_tag(tag);
				ring.encoder.push_digest(digest);
			}
		}
		ring.color_list.push(ring.encoder.digest());
		ring.inner_list.push(inner_list);
	}
	if !ring.settle() {
		ring.tell_place();
	}
	Ok(told(&mut ring))
}

fn told(ring: &mut Ring) -> Vec<Digest> {
	let mut rule_list = ring.next_color_list();
	rule_list.sort_unstable();
	rule_list.dedup();
	ring.encoder.restart("ring rule");
	for rule in &rule_list {
		ring.encoder.push_digest(*rule);
	}
	let whole = ring.encoder.digest();
	let mut found = Vec::with_capacity(ring.color_list.len());
	for color in &ring.color_list {
		ring.encoder.restart("ring member");
		ring.encoder.push_digest(whole);
		ring.encoder.push_digest(*color);
		found.push(ring.encoder.digest());
	}
	found
}
