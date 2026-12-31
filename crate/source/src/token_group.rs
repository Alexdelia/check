use crate::argument::is_opening;
use crate::token::Token;

const CLOSING_LIST: [char; 3] = [')', ']', '}'];

pub(crate) fn closes_group(token: &Token) -> bool {
	CLOSING_LIST.iter().any(|sign| token.is_sign(*sign))
}

pub(crate) fn part_list(inside: &[Token]) -> Vec<&[Token]> {
	let mut depth = 0_usize;
	let mut part_list: Vec<&[Token]> = inside
		.split(|token| {
			depth = depth_after(depth, token);
			depth == 0 && token.is_sign(',')
		})
		.collect();
	if part_list.last().is_some_and(|part| part.is_empty()) {
		let _: Option<&[Token]> = part_list.pop();
	}
	part_list
}

pub(crate) fn depth_after(depth: usize, token: &Token) -> usize {
	if is_opening(token) {
		depth.saturating_add(1)
	} else {
		depth.saturating_sub(usize::from(closes_group(token)))
	}
}
