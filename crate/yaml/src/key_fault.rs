use std::collections::HashMap;

use granit_parser::Marker;

use crate::key_name::KeyName;
use crate::open_map::NO_MAP;
use crate::scalar::Scalar;
use crate::step::{Step, step_stream};
use crate::yaml_error::{YamlError, number};

const SHOWN_SIZE: usize = 60;

#[derive(Debug, Default)]
struct Finder<'text> {
	found_list: Vec<YamlError>,
	open_list: Vec<Open<'text>>,
	shape_map: HashMap<usize, Shape>,
}

#[derive(Debug, Default)]
struct KnownKey<'text> {
	is_value_next: bool,
	line_map: HashMap<KeyName<'text>, u32>,
	merge: Option<Marker>,
}

#[derive(Debug)]
enum Open<'text> {
	List(OpenList),
	Map(KnownKey<'text>),
}

#[derive(Debug)]
struct OpenList {
	anchor: usize,
	holds_only_maps: bool,
	merge: Option<Marker>,
}

#[derive(Debug)]
enum Place {
	Key,
	Merged(Marker),
	Plain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Shape {
	Map,
	MapList,
	Other,
}

impl<'text> Finder<'text> {
	fn close(&mut self) {
		let Some(Open::List(list)) = self.open_list.pop() else {
			return;
		};
		if list.holds_only_maps {
			let _: Option<Shape> = self.shape_map.insert(list.anchor, Shape::MapList);
			return;
		}
		if let Some(place) = list.merge {
			self.found_list.push(YamlError::at(&place, NO_MAP));
		}
	}

	fn compare(&mut self, scalar: Scalar<'text>, place: &Marker) {
		let Some(Open::Map(known)) = self.open_list.last_mut() else {
			return;
		};
		let shown = shown_name(&scalar.text);
		let name = KeyName::of(scalar);
		known.merge = (name == KeyName::Merge).then_some(*place);
		if let Some(line) = known.line_map.insert(name, number(place.line())) {
			self.found_list.push(YamlError::at(
				place,
				format!("the key `{shown}` stands in line {line} already"),
			));
		}
	}

	fn place(&mut self, shape: Shape) -> Place {
		match self.open_list.last_mut() {
			Some(Open::List(list)) => {
				list.holds_only_maps &= shape == Shape::Map;
				Place::Plain
			}
			Some(Open::Map(known)) => {
				known.is_value_next = !known.is_value_next;
				if known.is_value_next {
					Place::Key
				} else {
					known.merge.take().map_or(Place::Plain, Place::Merged)
				}
			}
			None => Place::Plain,
		}
	}

	fn put(&mut self, shape: Shape) -> Place {
		let place = self.place(shape);
		if let (Place::Merged(marker), Shape::Other) = (&place, shape) {
			self.found_list.push(YamlError::at(marker, NO_MAP));
		}
		place
	}

	fn take(&mut self, step: Step<'text>, place: &Marker) {
		match step {
			Step::Alias(anchor) => {
				let shape = self.shape_map.get(&anchor).copied();
				let _: Place = self.put(shape.unwrap_or(Shape::Other));
			}
			Step::End => self.close(),
			Step::List(anchor) => {
				let merge = match self.place(Shape::MapList) {
					Place::Merged(marker) => Some(marker),
					Place::Key | Place::Plain => None,
				};
				self.open_list.push(Open::List(OpenList {
					anchor,
					holds_only_maps: true,
					merge,
				}));
			}
			Step::Map(anchor) => {
				let _: Place = self.put(Shape::Map);
				let _: Option<Shape> = self.shape_map.insert(anchor, Shape::Map);
				self.open_list.push(Open::Map(KnownKey::default()));
			}
			Step::Scalar(_, scalar) => {
				if matches!(self.put(Shape::Other), Place::Key) {
					self.compare(scalar, place);
				}
			}
		}
	}
}

pub fn key_fault_list(text: &str) -> Result<Vec<YamlError>, YamlError> {
	let mut finder = Finder::default();
	for result in step_stream(text) {
		let (step, place) = result?;
		finder.take(step, &place);
	}
	finder
		.found_list
		.sort_by_key(|found| (found.line, found.column));
	Ok(finder.found_list)
}

fn shown_name(name: &str) -> String {
	let start: String = name.chars().take(SHOWN_SIZE).collect();
	let end = if start.len() < name.len() { ".." } else { "" };
	format!("{shown}{end}", shown = start.escape_debug())
}
