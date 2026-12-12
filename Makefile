CARGO ?= $(or $(wildcard $(HOME)/bin/cargo),cargo)

.PHONY: check check-rust check-go check-typescript

check: check-rust check-go check-typescript

check-rust:
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --all-features --locked -- -D warnings
	$(CARGO) test --workspace --all-targets --all-features --locked

check-go:
	cd comps/golang && go vet ./...
	cd comps/golang && go test -race ./...

check-typescript:
	cd comps/typescript && npm ci
	cd comps/typescript && npm run check
