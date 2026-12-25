use std::fs;

use tempfile::TempDir;

use crate::object_hash::ObjectHash;
use crate::test_support::{ElfSection, elf_file};

fn hash(content: &[u8]) -> ObjectHash {
	let folder = TempDir::new().unwrap();
	let path = folder.path().join("binary");
	fs::write(&path, content).unwrap();
	ObjectHash::of_file(&path).unwrap()
}

fn elf(code: &str, debug: &str, mapping: &str, build_id: &str) -> Vec<u8> {
	elf_file(&[
		ElfSection::allocated(".text", code.as_bytes()),
		ElfSection::allocated(".note.gnu.build-id", build_id.as_bytes()),
		ElfSection::loose(".debug_info", debug.as_bytes()),
		ElfSection::loose("__llvm_covfun", mapping.as_bytes()),
	])
}

#[test]
fn debug_information_and_build_id_do_not_count() {
	assert_eq!(
		hash(&elf("code", "debug", "map", "id")),
		hash(&elf("code", "other debug", "map", "new")),
	);
}

#[test]
fn loaded_code_counts() {
	let before = hash(&elf("code", "debug", "map", "id"));
	let after = hash(&elf("edoc", "debug", "map", "id"));
	assert_ne!(before.code, after.code);
	assert_eq!(before.coverage, after.coverage);
}

#[test]
fn coverage_mapping_counts_for_coverage_only() {
	let before = hash(&elf("code", "debug", "map", "id"));
	let after = hash(&elf("code", "debug", "pam", "id"));
	assert_eq!(before.code, after.code);
	assert_ne!(before.coverage, after.coverage);
}

#[test]
fn size_of_zeroed_data_counts_without_reading_it() {
	let zeroed = |size: usize| {
		let mut section = ElfSection::allocated(".bss", &vec![1; size]);
		section.kind = 8;
		hash(&elf_file(&[section]))
	};
	assert_ne!(zeroed(4), zeroed(8));
	let mut other = ElfSection::allocated(".bss", &[2; 4]);
	other.kind = 8;
	assert_eq!(zeroed(4), hash(&elf_file(&[other])));
}

#[test]
fn section_name_counts() {
	let named = |name| hash(&elf_file(&[ElfSection::allocated(name, b"x")])).code;
	assert_ne!(named(".data"), named(".text"));
}

#[test]
fn other_formats_and_damaged_files_are_hashed_whole() {
	let good = elf("code", "debug", "map", "id");
	let mut no_section = good.clone();
	no_section[0x3c..0x3e].fill(0);
	let mut wrong_name_table = good.clone();
	wrong_name_table[0x3e] = 0xff;
	let cut = good[..good.len() - 1].to_vec();
	let mut far_table = good;
	far_table[0x28..0x30].fill(0xff);
	for content in [
		b"#!/bin/sh".to_vec(),
		Vec::new(),
		b"\x7fELF\x02\x01".to_vec(),
		no_section,
		wrong_name_table,
		cut,
		far_table,
	] {
		let mut longer = content.clone();
		longer.push(1);
		assert_eq!(hash(&content), hash(&content));
		assert_eq!(hash(&content).code, hash(&content).coverage);
		assert_ne!(hash(&content), hash(&longer));
	}
}

#[test]
fn memo_gives_the_hash_back() {
	let known = hash(&elf("code", "debug", "map", "id"));
	assert_eq!(ObjectHash::from_memo(&known.to_memo()), Some(known));
	assert_eq!(ObjectHash::from_memo(b"junk"), None);
	assert_eq!(ObjectHash::from_memo(b"\xff"), None);
	assert_eq!(ObjectHash::from_memo(b"a b"), None);
}
