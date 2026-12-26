CARGO ?= $(or $(wildcard $(HOME)/bin/cargo),cargo)

.PHONY: check check-rust check-go check-typescript

check: check-rust check-go check-typescript

check-rust:
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --all-features --locked -- -D warnings
	$(CARGO) test --workspace --all-targets --all-features --locked

check-go:
	cd comps/golang/confirm && go vet ./... && go test -race ./...
	cd comps/golang/rbac && go vet ./... && go test -race ./...

check-typescript:
	cd comps/typescript/confirm && npm ci && npm test
	cd comps/typescript/rbac && npm ci && npm run check
	cd comps/typescript/commerce && npm ci && npm test
	cd comps/typescript/commerce-satori && npm ci && npm run build
