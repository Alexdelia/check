use crate::atom_content::AtomContent;
use crate::layout::content;
use crate::number::{index, size, u64_at};
use crate::reference::{Reference, ReferenceTarget};
use crate::relocation::POINTER_KIND;

const LARGEST: usize = 512;
const LENGTH_WIDTH: usize = 8;
const LONGEST_TEXT: usize = 1024;

pub(crate) fn sample_content(object: &AtomContent<'_>, atom: usize) -> Option<Vec<u8>> {
	let found = content(object.elf, object.layout.extent_list.get(atom)?);
	let is_small = !found.is_empty() && found.len() <= LARGEST;
	(is_small && !object.table.list(atom).is_empty()).then(|| found.to_vec())
}

fn text(object: &AtomContent<'_>, holder: &[u8], reference: &Reference) -> Option<String> {
	let ReferenceTarget::Atom(target) = reference.target else {
		return None;
	};
	if reference.kind != POINTER_KIND || !object.table.list(index(target)).is_empty() {
		return None;
	}
	let length_at = size(reference.offset).ok()?.checked_add(LENGTH_WIDTH)?;
	let length = size(u64_at(holder, length_at).ok()?).ok()?;
	let start = size(reference.addend).ok()?;
	if length == 0 || length > LONGEST_TEXT {
		return None;
	}
	let found = content(object.elf, object.layout.extent_list.get(index(target))?)
		.get(start..start.checked_add(length)?)?;
	let is_path = |letter: char| letter.is_alphanumeric() || matches!(letter, '#' | ':' | '_');
	str::from_utf8(found)
		.ok()
		.filter(|path| path.chars().all(is_path))
		.map(str::to_owned)
}

pub(crate) fn text_list(object: &AtomContent<'_>, atom: usize, holder: &[u8]) -> Vec<String> {
	object
		.table
		.list(atom)
		.iter()
		.filter_map(|reference| text(object, holder, reference))
		.collect()
}
