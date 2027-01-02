use object::{LinkedProgram, PlacedName, PlacedSection};

const EDGE_NAME_LIST: [&[u8]; 17] = [
	b"__bss_start",
	b"__ehdr_start",
	b"__etext",
	b"__executable_start",
	b"__fini_array_end",
	b"__fini_array_start",
	b"__init_array_end",
	b"__init_array_start",
	b"__preinit_array_end",
	b"__preinit_array_start",
	b"_edata",
	b"_end",
	b"_etext",
	b"edata",
	b"end",
	b"etext",
	b"__GNU_EH_FRAME_HDR",
];
const SECTION_END_PREFIX: &[u8] = b"__stop_";
const SECTION_START_PREFIX: &[u8] = b"__start_";
const TABLE_NAME_LIST: [&[u8]; 3] = [b"_DYNAMIC", b"_GLOBAL_OFFSET_TABLE_", b"_TLS_MODULE_BASE_"];

pub(crate) fn is_made_by_linker(program: &LinkedProgram<'_>, place: &PlacedName<'_>) -> bool {
	TABLE_NAME_LIST.contains(&place.name)
		|| place.size == 0 && (is_edge(program, place) || is_section_edge(program, place))
}

const fn end(section: &PlacedSection<'_>) -> u64 {
	section.address.saturating_add(section.size)
}

fn is_edge(program: &LinkedProgram<'_>, place: &PlacedName<'_>) -> bool {
	EDGE_NAME_LIST.contains(&place.name)
		&& !program
			.section_list
			.iter()
			.any(|section| section.address < place.address && place.address < end(section))
}

fn is_section_edge(program: &LinkedProgram<'_>, place: &PlacedName<'_>) -> bool {
	let has_edge = |prefix: &[u8], edge: fn(&PlacedSection<'_>) -> u64| {
		place.name.strip_prefix(prefix).is_some_and(|name| {
			program
				.section_list
				.iter()
				.any(|section| section.name == name && edge(section) == place.address)
		})
	};
	has_edge(SECTION_START_PREFIX, |section| section.address) || has_edge(SECTION_END_PREFIX, end)
}
