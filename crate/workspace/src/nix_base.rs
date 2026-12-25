use std::path::PathBuf;

use crate::nix_binding::NixBinding;
use crate::nix_expression::expression_length;
use crate::nix_literal::{SLASH, path_of, word_length};

const DEPTH_LIMIT: usize = 8;
const FOREIGN_LIST: [&[u8]; 15] = [
	b"builtins",
	b"config",
	b"final",
	b"fetchTarball",
	b"inputs",
	b"lib",
	b"modulesPath",
	b"nixpkgs",
	b"out",
	b"pkgs",
	b"placeholder",
	b"prev",
	b"stdenv",
	b"super",
	b"system",
];
const KEYWORD_LIST: [&[u8]; 3] = [b"if", b"let", b"with"];
const PLACE_LIST: [&[u8]; 3] = [b".outPath", b".sourceInfo", b".sourceInfo.outPath"];
const ROOT_LIST: [&[u8]; 2] = [b"inputs.self", b"self"];
const SOURCE_LIST: [&[u8]; 8] = [
	b"cleanSource",
	b"cleanSourceWith",
	b"filterSource",
	b"gitTracked",
	b"path",
	b"sourceByRegex",
	b"toPath",
	b"toSource",
];
const TEXT_FUNCTION_LIST: [&[u8]; 2] = [b"builtins.toString", b"toString"];

#[derive(Debug)]
pub(crate) struct NixResolver<'shared> {
	own: NixBinding,
	shared: &'shared NixBinding,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum NixBase {
	Argument,
	Derived,
	Folder(PathBuf),
	Foreign,
	Root,
	Vague,
}

impl<'shared> NixResolver<'shared> {
	fn argument(&self, word: &[u8], depth: usize) -> NixBase {
		if self.own.parameter_set.contains(word) {
			return NixBase::Vague;
		}
		let Some(value_list) = self.shared.value_map.get(word) else {
			return NixBase::Argument;
		};
		match self.bound(value_list, depth) {
			NixBase::Argument | NixBase::Vague => NixBase::Vague,
			NixBase::Derived | NixBase::Folder(_) => NixBase::Derived,
			NixBase::Foreign => NixBase::Foreign,
			NixBase::Root => NixBase::Root,
		}
	}

	fn bound(&self, value_list: &[Vec<u8>], depth: usize) -> NixBase {
		let mut base_list: Vec<NixBase> = value_list
			.iter()
			.map(|value| self.resolved(value, depth))
			.collect();
		base_list.dedup();
		match <[NixBase; 1]>::try_from(base_list) {
			Ok([base]) => base,
			Err(several) if several.iter().any(NixBase::is_place) => NixBase::Derived,
			Err(_) => NixBase::Vague,
		}
	}

	fn built(&self, value: &[u8], depth: usize) -> NixBase {
		if !self.names_place(value, depth) {
			return NixBase::Vague;
		}
		let called = value
			.get(..expression_length(value, b" \n\t"))
			.unwrap_or_default();
		let function = called
			.rsplit(|byte| *byte == b'.')
			.next()
			.unwrap_or_default();
		let is_source = SOURCE_LIST.contains(&function)
			|| KEYWORD_LIST.contains(&function)
			|| word_length(function) != function.len()
			|| value.contains(&b'+');
		if is_source {
			NixBase::Derived
		} else {
			NixBase::Vague
		}
	}

	pub(crate) fn names_place(&self, value: &[u8], depth: usize) -> bool {
		let mut rest = value;
		while !rest.is_empty() {
			let length = word_length(rest);
			let (word, after) = rest.split_at_checked(length.max(1)).unwrap_or_default();
			let is_known = is_root(word)
				|| word.starts_with(b"./")
				|| word.starts_with(b"../")
				|| self.own.value_map.contains_key(word)
				|| self.shared.value_map.contains_key(word);
			if length > 0 && is_known && self.resolved(word, depth).is_place() {
				return true;
			}
			rest = after;
		}
		false
	}

	pub(crate) fn of(text: &[u8], shared: &'shared NixBinding) -> Self {
		Self {
			own: NixBinding::of(text),
			shared,
		}
	}

	pub(crate) fn resolved(&self, expression: &[u8], depth: usize) -> NixBase {
		let value = bare(expression);
		let Some(deeper) = depth.checked_add(1).filter(|next| *next < DEPTH_LIMIT) else {
			return NixBase::Vague;
		};
		if value.is_empty() {
			return NixBase::Foreign;
		}
		if word_length(value) == value.len() {
			return self.word(value, deeper);
		}
		self.built(value, deeper)
	}

	fn word(&self, word: &[u8], depth: usize) -> NixBase {
		if is_root(word) {
			return NixBase::Root;
		}
		if word.contains(&SLASH) {
			return if word.starts_with(&[SLASH]) {
				NixBase::Foreign
			} else {
				NixBase::Folder(path_of(word))
			};
		}
		if let Some(value_list) = self.own.value_map.get(word) {
			return self.bound(value_list, depth);
		}
		let head = word.split(|byte| *byte == b'.').next().unwrap_or(word);
		let is_foreign = FOREIGN_LIST.contains(&head)
			|| ROOT_LIST.contains(&head)
			|| self.own.input_set.contains(head)
			|| self.shared.input_set.contains(head)
			|| !matches!(head.first(), Some(byte) if byte.is_ascii_alphabetic() || *byte == b'_');
		if is_foreign {
			return NixBase::Foreign;
		}
		if head.len() == word.len() {
			return self.argument(word, depth);
		}
		let owner = PLACE_LIST
			.iter()
			.find_map(|place| word.strip_suffix(*place));
		match owner.map(|name| self.word(name, depth)) {
			Some(base) if base != NixBase::Vague => base,
			_ => match self.own.value_map.get(head) {
				Some(value_list) if self.bound(value_list, depth) == NixBase::Foreign => {
					NixBase::Foreign
				}
				_ => NixBase::Vague,
			},
		}
	}
}

impl NixBase {
	pub(crate) const fn is_place(&self) -> bool {
		matches!(self, Self::Derived | Self::Folder(_) | Self::Root)
	}
}

fn bare(expression: &[u8]) -> &[u8] {
	let value = expression.trim_ascii();
	let inside = value
		.strip_prefix(b"(")
		.and_then(|rest| rest.strip_suffix(b")"))
		.or_else(|| {
			value
				.strip_prefix(b"\"${")
				.and_then(|rest| rest.strip_suffix(b"}\""))
		})
		.filter(|rest| !rest.contains(&b'(') && !rest.contains(&b'"'))
		.or_else(|| {
			TEXT_FUNCTION_LIST
				.iter()
				.find_map(|function| value.strip_prefix(*function))
				.filter(|rest| matches!(rest.first(), Some(b' ' | b'(' | b'\n' | b'\t')))
		});
	inside.map_or(value, bare)
}

fn is_root(word: &[u8]) -> bool {
	ROOT_LIST.contains(&word)
		|| PLACE_LIST
			.iter()
			.any(|place| word.strip_suffix(*place).is_some_and(is_root))
}
