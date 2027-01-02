use std::collections::BTreeMap;

use crate::byte_path::{SEPARATOR, joined, normal, parent};
use crate::path_log::Landing;
use crate::way::LONGEST_LINK_CHAIN;

type LinkList = Vec<(Vec<u8>, Vec<u8>)>;

#[derive(Clone, Debug, Default)]
pub(crate) struct OwnLinkMap(BTreeMap<Vec<u8>, Vec<u8>>);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct LinkWay {
	pub end: Vec<u8>,
	pub link_list: Vec<Vec<u8>>,
}

impl OwnLinkMap {
	pub(crate) fn add(&mut self, link: Vec<u8>, target: Vec<u8>) {
		drop(self.0.insert(link, target));
	}

	pub(crate) fn forget(&mut self, link: &[u8]) {
		drop(self.0.remove(link));
	}

	pub(crate) fn is_empty(&self) -> bool {
		self.0.is_empty()
	}

	fn put(&mut self, folder: &[u8], link_list: LinkList) {
		self.0.extend(
			link_list
				.into_iter()
				.map(|(rest, target)| ([folder, rest.as_slice()].concat(), target)),
		);
	}

	pub(crate) fn rename(&mut self, from: &[u8], to: &[u8], landing: Landing) {
		let moved = self.taken(from);
		let other = self.taken(to);
		self.put(to, moved);
		if landing == Landing::Exchange {
			self.put(from, other);
		}
	}

	fn step(&self, path: &[u8], follows: bool) -> Option<(Vec<u8>, Vec<u8>)> {
		let end = follows.then_some(path.len());
		path.iter()
			.enumerate()
			.skip(1)
			.filter_map(|(at, byte)| (*byte == SEPARATOR).then_some(at))
			.chain(end)
			.find_map(|at| {
				let (link, rest) = path.split_at_checked(at)?;
				let target = joined(parent(link), self.0.get(link)?);
				let next = normal([target.as_slice(), rest].concat());
				Some((link.to_vec(), next))
			})
	}

	fn taken(&mut self, folder: &[u8]) -> LinkList {
		let is_inside = |link: &[u8]| {
			link.strip_prefix(folder)
				.is_some_and(|rest| matches!(rest.first(), None | Some(&SEPARATOR)))
		};
		self.0
			.extract_if(.., |link, _| is_inside(link))
			.map(|(link, target)| {
				(
					link.get(folder.len()..).unwrap_or_default().to_vec(),
					target,
				)
			})
			.collect()
	}

	pub(crate) fn way(&self, path: Vec<u8>, follows: bool) -> LinkWay {
		let mut way = LinkWay {
			end: path,
			link_list: Vec::new(),
		};
		if self.is_empty() {
			return way;
		}
		while way.link_list.len() < LONGEST_LINK_CHAIN {
			let Some((link, next)) = self.step(&way.end, follows) else {
				break;
			};
			way.link_list.push(link);
			way.end = next;
		}
		way
	}
}
