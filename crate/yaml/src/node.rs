use serde_json::Value;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Node {
	Flag(bool),
	List(Vec<Yaml>),
	Map(Vec<(String, Yaml)>),
	Null,
	Number(i64),
	Text(String),
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Yaml {
	pub line: u32,
	pub node: Node,
}

impl Yaml {
	#[must_use]
	pub fn get(&self, name: &str) -> Option<&Self> {
		let Node::Map(pair_list) = &self.node else {
			return None;
		};
		pair_list
			.iter()
			.find(|(known, _)| known == name)
			.map(|(_, value)| value)
	}

	#[must_use]
	pub fn list(&self) -> Option<&[Self]> {
		if let Node::List(list) = &self.node {
			return Some(list);
		}
		None
	}

	#[must_use]
	pub fn text(&self) -> Option<&str> {
		if let Node::Text(text) = &self.node {
			return Some(text);
		}
		None
	}
}

impl From<&Yaml> for Value {
	fn from(yaml: &Yaml) -> Self {
		match &yaml.node {
			Node::Flag(flag) => Self::Bool(*flag),
			Node::List(list) => Self::Array(list.iter().map(Self::from).collect()),
			Node::Map(pair_list) => Self::Object(
				pair_list
					.iter()
					.map(|(name, value)| (name.clone(), Self::from(value)))
					.collect(),
			),
			Node::Null => Self::Null,
			Node::Number(number) => Self::from(*number),
			Node::Text(text) => Self::String(text.clone()),
		}
	}
}
