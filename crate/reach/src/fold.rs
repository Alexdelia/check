use object::{Digest, Encoder};

use crate::Undecided;
use crate::atom_graph::{AtomGraph, Edge};
use crate::number::{index, small};
use crate::ring::ring_digest_list;

const NEW: u32 = u32::MAX;

pub(crate) struct Fold<'graph, 'table> {
	digest_list: Vec<Option<Digest>>,
	encoder: Encoder,
	graph: &'graph AtomGraph<'table>,
	low_list: Vec<u32>,
	next: u32,
	order_list: Vec<u32>,
	stack: Vec<u32>,
}

struct Step {
	node: u32,
	position: usize,
}

impl<'graph, 'table> Fold<'graph, 'table> {
	fn close(&mut self, node: u32) -> Result<(), Undecided> {
		let start = self
			.stack
			.iter()
			.rposition(|member| *member == node)
			.ok_or(Undecided::TooLarge)?;
		let member_list = self.stack.split_off(start);
		let is_ring = member_list.len() > 1
			|| self
				.graph
				.edge_list(node)
				.any(|edge| edge == Edge::Node(node));
		if is_ring {
			let found = ring_digest_list(self.graph, self, &member_list)?;
			for (member, digest) in member_list.iter().zip(found) {
				self.set(*member, digest);
			}
			return member_list.iter().try_for_each(|member| {
				let one = self.graph.one(*member, &self.digest_list);
				self.told(*member, one.is_some())
			});
		}
		let one = self.graph.one(node, &self.digest_list);
		self.told(node, one.is_some())?;
		let digest = one.unwrap_or_else(|| self.digest(node));
		self.set(node, digest);
		Ok(())
	}

	fn digest(&mut self, node: u32) -> Digest {
		let own = self.graph.own(node);
		if self.graph.edge(node, 0).is_none() {
			return own;
		}
		self.encoder.restart("reach");
		self.encoder.push_digest(own);
		for edge in self.graph.edge_list(node) {
			let (tag, digest) = known(self.graph, &self.digest_list, edge);
			self.encoder.push_tag(tag);
			self.encoder.push_digest(digest);
		}
		self.encoder.digest()
	}

	fn enter(&mut self, node: u32, call_list: &mut Vec<Step>) -> Result<(), Undecided> {
		set(&mut self.order_list, node, self.next);
		set(&mut self.low_list, node, self.next);
		self.next = self
			.next
			.checked_add(1)
			.filter(|next| *next != NEW)
			.ok_or(Undecided::TooLarge)?;
		self.stack.push(node);
		call_list.push(Step { node, position: 0 });
		Ok(())
	}

	pub(crate) fn known(&self, edge: Edge) -> (u8, Digest) {
		known(self.graph, &self.digest_list, edge)
	}

	fn leave(&mut self, node: u32, parent: Option<u32>) -> Result<(), Undecided> {
		let low = get(&self.low_list, node);
		if low == get(&self.order_list, node) {
			return self.close(node);
		}
		if let Some(above) = parent {
			self.lower(above, low);
		}
		Ok(())
	}

	fn lower(&mut self, node: u32, reached: u32) {
		let low = get(&self.low_list, node).min(reached);
		set(&mut self.low_list, node, low);
	}

	pub(crate) fn new(
		graph: &'graph AtomGraph<'table>,
		leaf_list: Vec<Option<Digest>>,
	) -> Result<Self, Undecided> {
		let count = graph.node_count();
		let _: u32 = small(count)?;
		let mut digest_list = leaf_list;
		digest_list.resize(count, None);
		Ok(Self {
			digest_list,
			encoder: Encoder::default(),
			graph,
			low_list: vec![NEW; count],
			next: 0,
			order_list: vec![NEW; count],
			stack: Vec::new(),
		})
	}

	pub(crate) fn reach(&mut self, start: u32) -> Result<Digest, Undecided> {
		if let Some(known) = self.settled(start) {
			return Ok(known);
		}
		let mut call_list = Vec::new();
		self.enter(start, &mut call_list)?;
		while let Some(step) = call_list.last_mut() {
			let node = step.node;
			let edge = self.graph.edge(node, step.position);
			step.position = step.position.saturating_add(1);
			match edge {
				Some(Edge::Leaf(_)) => {}
				Some(Edge::Node(target)) => {
					let order = get(&self.order_list, target);
					if self.settled(target).is_some() {
						continue;
					}
					if order == NEW {
						self.enter(target, &mut call_list)?;
					} else {
						self.lower(node, order);
					}
				}
				None => {
					let _: Option<Step> = call_list.pop();
					let parent = call_list.last().map(|above| above.node);
					self.leave(node, parent)?;
				}
			}
		}
		self.settled(start).ok_or(Undecided::TooLarge)
	}

	fn set(&mut self, node: u32, digest: Digest) {
		if let Some(place) = self.digest_list.get_mut(index(node)) {
			*place = Some(digest);
		}
	}

	pub(crate) fn settled(&self, node: u32) -> Option<Digest> {
		self.digest_list.get(index(node)).copied().flatten()
	}

	pub(crate) fn through(&mut self, node: u32) -> Result<Digest, Undecided> {
		let edge_list: Vec<Edge> = self.graph.edge_list(node).collect();
		for edge in edge_list {
			if let Edge::Node(target) = edge
				&& target != node
			{
				let _: Digest = self.reach(target)?;
			}
		}
		Ok(self.digest(node))
	}

	fn told(&self, node: u32, is_even: bool) -> Result<(), Undecided> {
		match self.graph.must_be_even(node) {
			Some(name) if !is_even => Err(Undecided::Ambiguous(self.graph.text_of(name))),
			Some(_) | None => Ok(()),
		}
	}
}

fn get(list: &[u32], node: u32) -> u32 {
	list.get(index(node)).copied().unwrap_or(NEW)
}

fn known(graph: &AtomGraph<'_>, digest_list: &[Option<Digest>], edge: Edge) -> (u8, Digest) {
	match edge {
		Edge::Leaf(leaf) => (0, graph.name(leaf)),
		Edge::Node(node) => (
			1,
			digest_list
				.get(index(node))
				.copied()
				.flatten()
				.unwrap_or_default(),
		),
	}
}

fn set(list: &mut [u32], node: u32, value: u32) {
	if let Some(place) = list.get_mut(index(node)) {
		*place = value;
	}
}
