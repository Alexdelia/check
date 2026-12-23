use verdict::JudgeEnd;

pub(crate) fn stronger(known: JudgeEnd, next: JudgeEnd) -> JudgeEnd {
	if rank(&next) > rank(&known) {
		next
	} else {
		known
	}
}

const fn rank(end: &JudgeEnd) -> u8 {
	match end {
		JudgeEnd::Broken(_) | JudgeEnd::TimedOut => 1,
		JudgeEnd::Judged => 0,
		JudgeEnd::Stopped => 2,
	}
}
