use std::fmt::{self, Formatter};
use std::slice;

use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::Finding;
use crate::tool::json_draft::{Draft, DraftWeight, Inner, Place, add_place_list, adopt};
use crate::tool::json_fact::{Fact, Scalar};
use crate::tool::json_key::Role;

#[derive(Clone, Debug, Default)]
pub(crate) struct Walked {
	pub draft_list: Vec<Draft>,
	pub is_unclear: bool,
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
	is_map: bool,
	is_unclear: bool,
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
		if key.role == Role::Catalog {
			value.is_unclear = false;
			value
				.draft_list
				.retain(|draft| matches!(draft.weight, DraftWeight::Bare | DraftWeight::Whole));
		}
		self.is_unclear |= value.is_unclear;
		if self.draft_list.is_empty() {
			self.draft_list = value.draft_list;
		} else {
			self.draft_list.append(&mut value.draft_list);
		}
		if matches!(key.role, Role::Catalog | Role::Keyed | Role::None) && value.fact.is_none() {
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
		if let Some(remark) = fact.remark()
			&& adopt(&mut self.draft_list, &remark)
		{
			return self;
		}
		let inner = Inner::of(&self.draft_list);
		if let Some(draft) = fact.draft(inner) {
			self.draft_list
				.retain(|known| !known.is_bare() && !known.is_waiting());
			self.draft_list.push(draft);
		} else if fact.is_passed() {
			self.draft_list
				.retain(|known| !(known.is_open && known.is_bare()));
		} else {
			self.draft_list.retain(|known| {
				!(inner.has_error && known.is_open && known.weight == DraftWeight::State)
			});
		}
		self
	}

	fn is_lost(&self, role: Role) -> bool {
		let fact = self.fact.as_deref();
		self.draft_list.is_empty()
			&& if role == Role::Reported {
				self.is_map && !fact.is_some_and(Fact::is_harmless)
			} else {
				fact.is_some_and(Fact::is_unclear)
			}
	}

	fn listed(mut self, role: Role) -> Self {
		if role == Role::Reported && self.draft_list.is_empty() {
			let item = self.fact.as_deref().and_then(Fact::item);
			self.draft_list.extend(item.map(Draft::item));
		}
		self.is_unclear |= self.is_lost(role);
		for draft in &mut self.draft_list {
			draft.is_open = false;
		}
		let Scalar::Text(text) = &self.scalar else {
			return self;
		};
		let written = text.trim();
		if role == Role::Reported && !written.is_empty() {
			self.draft_list.push(Draft::item(Finding::error(written)));
		}
		self.is_unclear |= role == Role::Keyed && written.contains(char::is_whitespace);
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
			is_unclear: node.is_unclear,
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
		let place = v.contains(['.', '/']).then(|| Place::other(v.to_owned()));
		let role = Role::of(v);
		Ok(Key {
			role: if role == Role::None && place.is_some() {
				Role::Keyed
			} else {
				role
			},
			place,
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
		let mut node = Node {
			is_map: true,
			..Node::default()
		};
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
		while let Some(value) = seq.next_element_seed(self)? {
			let mut item = value.listed(self.role);
			node.draft_list.append(&mut item.draft_list);
			node.is_unclear |= item.is_unclear;
			if self.role == Role::Line && matches!(node.scalar, Scalar::None) {
				node.scalar = item.scalar;
			}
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
