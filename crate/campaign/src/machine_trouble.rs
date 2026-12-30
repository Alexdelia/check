const TEXT_LIST: [&str; 4] = [
	"fork: Resource temporarily unavailable",
	"Cannot allocate memory",
	"No space left on device",
	"Too many open files",
];

pub(crate) fn machine_trouble(text: &str) -> Option<&'static str> {
	TEXT_LIST.into_iter().find(|known| text.contains(known))
}
