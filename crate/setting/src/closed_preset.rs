use crate::{Check, Kind};

const CLOSED_LIST: [&str; 16] = [
	"biome-format",
	"deadnix",
	"gitleaks",
	"hadolint",
	"nixfmt",
	"ruff",
	"ruff-format",
	"rustfmt",
	"shellcheck",
	"shfmt",
	"statix",
	"stylua",
	"taplo-format",
	"typos",
	"yamlfmt",
	"yamllint",
];

#[must_use]
pub fn is_closed(check: &Check) -> bool {
	matches!(check.kind, Kind::Policy(_))
		|| check
			.preset
			.as_deref()
			.is_some_and(|name| CLOSED_LIST.contains(&name))
}
