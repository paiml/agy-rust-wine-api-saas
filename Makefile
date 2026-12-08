.PHONY: run verify test docker-build docker-smoke

run:
	cargo run

verify:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

test:
	cargo test

docker-build:
	docker build -t wine-api:local .

docker-smoke: docker-build
	./deploy/smoke-test.sh --local
