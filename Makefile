check:
	@bash scripts/check.sh

test:
	@cargo test --locked -q

fmt:
	@cargo fmt --all

golden:
	@COGSBEACON_UPDATE_GOLDEN=1 cargo test --test report golden_files_match -q

bench:
	@cargo run --release -q --example bench -- 1000000

.PHONY: check test fmt golden bench
