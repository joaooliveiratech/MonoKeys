APP_NAME := MonoKeys
BUNDLE_ID := com.joaooliveira.monokeys
BUILD_APP := target/bundle/$(APP_NAME).app
INSTALL_DIR := /Applications/$(APP_NAME).app
LSREGISTER := /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister

.PHONY: run test lint build bundle install tour clean

run:
	cargo run -p monokeys

test:
	cargo test --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

build:
	cargo build --release -p monokeys

bundle: build
	rm -rf "$(BUILD_APP)"
	mkdir -p "$(BUILD_APP)/Contents/MacOS" "$(BUILD_APP)/Contents/Resources"
	cp target/release/monokeys "$(BUILD_APP)/Contents/MacOS/monokeys"
	cp Resources/Info.plist "$(BUILD_APP)/Contents/Info.plist"
	swift scripts/icon.swift target/bundle/AppIcon.iconset
	iconutil -c icns target/bundle/AppIcon.iconset -o "$(BUILD_APP)/Contents/Resources/AppIcon.icns"
	codesign --force --sign - "$(BUILD_APP)"

install: bundle
	-killall monokeys 2>/dev/null || true
	rm -rf "$(INSTALL_DIR)" "$(HOME)/Applications/$(APP_NAME).app" "$(HOME)/Library/Caches/$(BUNDLE_ID)"
	cp -R "$(BUILD_APP)" "$(INSTALL_DIR)"
	rm -rf "$(BUILD_APP)"
	"$(LSREGISTER)" -f "$(INSTALL_DIR)"

tour:
	rm -rf target/tour
	cargo test -p monokeys --test ui -- tour
	swift scripts/icon.swift target/tour/AppIcon.iconset
	uv run --with pillow python scripts/tour.py

clean:
	cargo clean
