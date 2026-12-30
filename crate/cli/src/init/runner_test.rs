use super::runner::runner_size;

#[test]
fn a_runner_is_looked_through_with_its_options() {
	for line in [
		"| black .",
		"uv run | black .",
		"uv run --frozen --with x --python 3.12 | black .",
		"uv --directory sub run --no-sync -m | black .",
		"uv run -- | black .",
		"uvx --from black[d] | black .",
		"python3.12 -I -m | black .",
		"uv run python -W ignore -m | black .",
		"poetry -C sub run | black .",
		"hatch -e lint run | black .",
		"npx --yes --package prettier | prettier --write .",
		"pnpm | prettier --write .",
		"nix develop .#lint --command | black .",
		"nix develop --command uv run --frozen | black .",
		"| python script.py -m black",
		"| nix fmt",
	] {
		let argv: Vec<String> = line
			.split_whitespace()
			.filter(|word| *word != "|")
			.map(str::to_owned)
			.collect();
		let wanted = line
			.split_whitespace()
			.position(|word| word == "|")
			.unwrap();
		assert_eq!(runner_size(&argv), wanted, "{line}");
	}
}
