use std::fmt::{self, Formatter};
use std::rc::Rc;
use std::slice;

use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::tool::json_fact::{Draft, Fact, Place, Scalar};
use crate::tool::json_key::Role;

const PLACE_LIMIT: usize = 8;

#[derive(Clone, Debug, Default)]
pub(crate) struct Walked {
	pub draft_list: Vec<Draft>,
}

struct Key {
	place: Option<Place>,
	role: Role,
}

struct KeySeed;

#[derive(Default)]
struct Node {
	draft_list: Vec<Draft>,
	fact: Option<Box<Fact>>,
	scalar: Scalar,
}

#[derive(Clone, Copy, Default)]
struct NodeSeed {
	role: Role,
}

impl Node {
	fn add(&mut self, key: &Key, mut value: Self) {
		if let Some(place) = &key.place {
			add_place_list(&mut value.draft_list, slice::from_ref(place));
		}
		if self.draft_list.is_empty() {
			self.draft_list = value.draft_list;
		} else {
			self.draft_list.append(&mut value.draft_list);
		}
		if key.role == Role::None && value.fact.is_none() {
			return;
		}
		let fact = self.fact.get_or_insert_default();
		if let Some(nested) = value.fact {
			fact.add_nested(key.role, *nested);
		}
		fact.add_scalar(key.role, value.scalar);
	}

	fn close(mut self) -> Self {
		let Some(fact) = self.fact.as_mut() else {
			return self;
		};
		fact.settle();
		add_place_list(&mut self.draft_list, fact.path_list());
		if fact.adopt(&mut self.draft_list) {
			return self;
		}
		if let Some(draft) = fact.draft(!self.draft_list.is_empty()) {
			self.draft_list.retain(|inner| !inner.is_bare);
			self.draft_list.push(draft);
		}
		self
	}

	fn of(scalar: Scalar) -> Self {
		Self {
			scalar,
			..Self::default()
		}
	}
}

impl<'json> Deserialize<'json> for Walked {
	fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
	where
		D: Deserializer<'json>,
	{
		let node = NodeSeed::default().deserialize(deserializer)?;
		Ok(Self {
			draft_list: node.draft_list,
		})
	}
}

impl<'json> DeserializeSeed<'json> for KeySeed {
	type Value = Key;

	fn deserialize<D>(self, deserializer: D) -> Result<Key, D::Error>
	where
		D: Deserializer<'json>,
	{
		deserializer.deserialize_str(self)
	}
}

impl Visitor<'_> for KeySeed {
	type Value = Key;

	fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
		formatter.write_str("a key")
	}

	fn visit_str<E>(self, v: &str) -> Result<Key, E>
	where
		E: Error,
	{
		Ok(Key {
			place: v.contains(['.', '/']).then(|| Place {
				is_named: false,
				text: Rc::from(v),
			}),
			role: Role::of(v),
		})
	}
}

impl<'json> DeserializeSeed<'json> for NodeSeed {
	type Value = Node;

	fn deserialize<D>(self, deserializer: D) -> Result<Node, D::Error>
	where
		D: Deserializer<'json>,
	{
		deserializer.deserialize_any(self)
	}
}

impl<'json> Visitor<'json> for NodeSeed {
	type Value = Node;

	fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
		formatter.write_str("JSON")
	}

	fn visit_bool<E>(self, v: bool) -> Result<Node, E>
	where
		E: Error,
	{
		Ok(Node::of(Scalar::Truth(v)))
	}

	fn visit_f64<E>(self, _: f64) -> Result<Node, E>
	where
		E: Error,
	{
		Ok(Node::default())
	}

	fn visit_i64<E>(self, _: i64) -> Result<Node, E>
	where
		E: Error,
	{
		Ok(Node::default())
	}

	fn visit_map<A>(self, mut map: A) -> Result<Node, A::Error>
	where
		A: MapAccess<'json>,
	{
		let mut node = Node::default();
		while let Some(key) = map.next_key_seed(KeySeed)? {
			let value = map.next_value_seed(Self { role: key.role })?;
			node.add(&key, value);
		}
		Ok(node.close())
	}

	fn visit_seq<A>(self, mut seq: A) -> Result<Node, A::Error>
	where
		A: SeqAccess<'json>,
	{
		let mut node = Node::default();
		while let Some(mut value) = seq.next_element_seed(Self::default())? {
			node.draft_list.append(&mut value.draft_list);
		}
		Ok(node)
	}

	fn visit_str<E>(self, v: &str) -> Result<Node, E>
	where
		E: Error,
	{
		Ok(if self.role == Role::None {
			Node::default()
		} else {
			Node::of(Scalar::Text(v.to_owned()))
		})
	}

	fn visit_u64<E>(self, v: u64) -> Result<Node, E>
	where
		E: Error,
	{
		Ok(Node::of(
			u32::try_from(v).map_or(Scalar::None, Scalar::Number),
		))
	}

	fn visit_unit<E>(self) -> Result<Node, E>
	where
		E: Error,
	{
		Ok(Node::default())
	}
}

fn add_place_list(draft_list: &mut [Draft], place_list: &[Place]) {
	if place_list.is_empty() {
		return;
	}
	for draft in draft_list {
		draft.add_place_list(place_list, PLACE_LIMIT);
	}
}
