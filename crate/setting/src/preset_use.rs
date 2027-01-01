use std::path::Path;

use crate::{Preset, PresetInput};

const PROBE_ARGUMENT: &str = "--check-probe";
const PROBE_CONFIG: &str = "check-probe";

pub(crate) fn uses_argument(preset: &Preset, input: &PresetInput<'_>) -> bool {
	let argument = [PROBE_ARGUMENT.to_owned()];
	differs(
		preset,
		input,
		&PresetInput {
			argument: Some(&argument),
			..plain(input)
		},
	)
}

pub(crate) fn uses_config(preset: &Preset, input: &PresetInput<'_>) -> bool {
	differs(
		preset,
		input,
		&PresetInput {
			config: Some(Path::new(PROBE_CONFIG)),
			..plain(input)
		},
	)
}

fn differs(preset: &Preset, input: &PresetInput<'_>, tuned: &PresetInput<'_>) -> bool {
	preset.kind(tuned) != preset.kind(&plain(input))
}

const fn plain<'input>(input: &PresetInput<'input>) -> PresetInput<'input> {
	PresetInput {
		argument: None,
		config: None,
		..*input
	}
}
