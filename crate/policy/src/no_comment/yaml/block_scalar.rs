use crate::line::line_list;

const DOCUMENT_MARK_LIST: [&[u8]; 2] = [b"---", b"..."];

pub(super) struct BlockScalar {
	pub explicit: Option<usize>,
	pub least_indentation: usize,
}

impl BlockScalar {
	pub(super) fn len(&self, following: &[u8]) -> usize {
		let mut content_indentation = self.explicit;
		let mut len = 0_usize;
		for line in line_list(following) {
			let indentation = line.body.iter().take_while(|byte| **byte == b' ').count();
			let is_blank = line.body.trim_ascii().is_empty();
			if !is_blank {
				let least = *content_indentation
					.get_or_insert_with(|| indentation.max(self.least_indentation));
				let ends_document = indentation == 0
					&& DOCUMENT_MARK_LIST
						.iter()
						.any(|mark| line.body.starts_with(mark));
				if indentation < least || ends_document {
					break;
				}
			}
			len = len
				.saturating_add(line.body.len())
				.saturating_add(line.terminator.len());
		}
		len
	}
}
