use std::fs;

const RELEASE: &str = "/proc/sys/kernel/osrelease";
// https://git.kernel.org/linus/cce436aafc2abad691fdd37de63ec8a4490b42ce
const WITHOUT_LOSS: (u32, u32) = (6, 18);

pub(crate) fn keeps_every_answer() -> bool {
	fs::read_to_string(RELEASE).is_ok_and(|release| is_without_loss(&release))
}

pub(crate) fn is_without_loss(release: &str) -> bool {
	let mut number_list = release
		.split(|letter: char| !letter.is_ascii_digit())
		.map(str::parse);
	match (number_list.next(), number_list.next()) {
		(Some(Ok(major)), Some(Ok(minor))) => (major, minor) >= WITHOUT_LOSS,
		_ => false,
	}
}
