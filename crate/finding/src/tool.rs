pub(crate) mod any_json;
#[cfg(test)]
mod any_json_test;
#[cfg(test)]
mod any_json_verdict_test;
pub(crate) mod biome;
#[cfg(test)]
mod biome_test;
pub(crate) mod cargo;
mod cargo_block;
pub(crate) mod cargo_deny;
mod cargo_deny_log;
#[cfg(test)]
mod cargo_deny_log_test;
#[cfg(test)]
mod cargo_deny_test;
mod cargo_diagnostic;
#[cfg(test)]
mod cargo_failure_test;
pub(crate) mod cargo_machete;
#[cfg(test)]
mod cargo_machete_test;
pub(crate) mod cargo_outdated;
#[cfg(test)]
mod cargo_outdated_test;
#[cfg(test)]
mod cargo_test;
pub(crate) mod deadnix;
#[cfg(test)]
mod deadnix_test;
pub(crate) mod doctest;
#[cfg(test)]
mod doctest_test;
pub(crate) mod gcc;
#[cfg(test)]
mod gcc_test;
pub(crate) mod github;
#[cfg(test)]
mod github_test;
pub(crate) mod gitleaks;
#[cfg(test)]
mod gitleaks_test;
pub(crate) mod hadolint;
#[cfg(test)]
mod hadolint_test;
mod json;
pub(crate) mod json_draft;
mod json_fact;
pub(crate) mod json_key;
#[cfg(test)]
mod json_key_test;
pub(crate) mod json_state;
mod json_told;
pub(crate) mod json_walk;
mod network_failure;
#[cfg(test)]
mod network_failure_test;
mod output;
pub(crate) mod path_list;
#[cfg(test)]
mod path_list_test;
pub(crate) mod pattern;
#[cfg(test)]
mod pattern_test;
#[cfg(test)]
mod raw_test;
mod redaction;
#[cfg(test)]
mod redaction_test;
#[cfg(test)]
mod repairable_test;
pub(crate) mod ruff;
#[cfg(test)]
mod ruff_test;
pub(crate) mod rustfmt;
#[cfg(test)]
mod rustfmt_test;
pub(crate) mod sarif;
pub(crate) mod sarif_document;
mod sarif_location;
#[cfg(test)]
mod sarif_location_test;
#[cfg(test)]
mod sarif_test;
pub(crate) mod shellcheck;
#[cfg(test)]
mod shellcheck_test;
pub(crate) mod statix;
#[cfg(test)]
mod statix_test;
pub(crate) mod tap;
pub(crate) mod tap_line;
mod tap_place;
#[cfg(test)]
mod tap_test;
pub(crate) mod typos;
#[cfg(test)]
mod typos_test;

pub(crate) use output::Output;
