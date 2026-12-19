.PHONY: dev install build local-build test clean docker-up docker-down docker-build

dev:
	@echo "Starting Nex daemon + Web UI..."
	bun run dev

install:
	@echo "Installing nex CLI binary..."
	cargo install --path apps/core

build:
	docker compose build

local-build:
	bun run build

test:
	cargo test --workspace

docker-up:
	docker compose up --build -d

docker-down:
	docker compose down

docker-build:
	docker compose build

clean:
	cargo clean
	rm -rf apps/web/dist
