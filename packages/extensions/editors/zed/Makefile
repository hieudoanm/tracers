TARGET := wasm32-wasip2
OUT := download

.PHONY: build package clean

build:
	cargo build --release --locked --target $(TARGET)

# Zed builds extensions from source, so the tarball ships the crate plus the
# declarative parts (languages/, grammars/) that extension.toml references.
package: build
	rm -rf $(OUT)
	mkdir -p $(OUT)
	tar -czf $(OUT)/extension-zed-tracers.tar.gz \
		--exclude='*/node_modules' \
		extension.toml Cargo.toml Cargo.lock src languages grammars

clean:
	rm -rf target $(OUT)
