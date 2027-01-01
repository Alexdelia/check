use crate::difference::Difference;

const COUNT_MARK: &str = "; in ";

fn is_same(known: &Difference, other: &Difference) -> bool {
	if known.check.is_none() {
		return known == other;
	}
	let same_detail = Difference {
		detail: known.detail.clone(),
		..other.clone()
	};
	*known == same_detail
}

pub(crate) fn is_told_as(detail: &str, reason: &str) -> bool {
	detail
		.strip_prefix(reason)
		.is_some_and(|rest| rest.is_empty() || rest.starts_with(COUNT_MARK))
}

pub(crate) fn joined(all: Vec<Difference>) -> Vec<Difference> {
	let mut counted_list: Vec<(Difference, usize)> = Vec::new();
	for difference in all {
		let known = counted_list
			.iter_mut()
			.find(|(known, _)| is_same(known, &difference));
		if let Some((_, count)) = known {
			*count = count.saturating_add(1);
		} else {
			counted_list.push((difference, 1));
		}
	}
	counted_list
		.into_iter()
		.map(|(difference, count)| {
			if count == 1 {
				return difference;
			}
			Difference {
				detail: format!(
					"{detail}{COUNT_MARK}{count} answers",
					detail = difference.detail
				),
				..difference
			}
		})
		.collect()
}
