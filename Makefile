.PHONY: build run test

build:
	docker compose run --rm llgc cargo build --release

run: build
	./target/release/llgc

test:
	docker compose run --rm llgc cargo test
