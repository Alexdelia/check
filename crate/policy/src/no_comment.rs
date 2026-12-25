mod bash;
#[cfg(test)]
mod bash_test;
mod candidate;
mod comment;
mod cursor;
mod exemption;
#[cfg(test)]
mod exemption_test;
mod judge;
#[cfg(test)]
mod judge_test;
mod language;
mod nix;
#[cfg(test)]
mod nix_test;
mod python;
#[cfg(test)]
mod python_test;
mod quote;
mod rust;
#[cfg(test)]
mod rust_test;
mod slash;
mod toml;
#[cfg(test)]
mod toml_test;
mod typescript;
#[cfg(test)]
mod typescript_test;
mod yaml;
#[cfg(test)]
mod yaml_test;

pub(crate) use judge::judge;
