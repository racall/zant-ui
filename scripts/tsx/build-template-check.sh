#!/bin/sh
# End-to-end check of the `scaffold/template-ts` application with
# `zant_build::tsx_app()`: copy the template to a temp directory,
# create the project with `zant create`, build it and start the binary headless with `ZANT_SNAPSHOT`.
# Never opens a visible window.
#
# The template is the project `zant create` writes; it exercises the whole
# stack (TSX codegen, native modules, the app layer); the failure output says
# which step failed.
#
# Usage: scripts/tsx/build-template-check.sh [--release] [--compile-only]

set -eu

repo=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cargo="$repo/scripts/cargo.sh"
target="$repo/target/tsx-template-check"
release=""
snapshot=yes
for arg in "$@"; do
    case "$arg" in
        --release) release=--release ;;
        --compile-only) snapshot=no ;;
        *) echo "unknown option: $arg" >&2; exit 2 ;;
    esac
done

mkdir -p "$target"
work=$(mktemp -d "$repo/target/zant-template-check.XXXXXX")
trap 'rm -rf "$work"' EXIT HUP INT TERM

# Build the CLI, then exercise the same project creation path as users.
cd "$repo"
"$cargo" build --locked -p zant-cli --bin zant
cd "$work"
"$repo/target/debug/zant" create demo --yes --title "Zant Template Check" --bundle-id dev.zant.template-check
app="$work/demo"
ls -R "$app"
test ! -e "$app/build.rs"
test ! -e "$app/native/lib.rs"
test ! -e "$app/native/spec.rs"
test -z "$(find "$app/src" -name '*.rs' -print)"
cd "$app"
# `build.rs` → `zant_build::tsx_app()` compiles src/**/*.tsx and native/*.ts.
# A new standalone workspace needs its initial lockfile before --locked.
"$cargo" generate-lockfile --manifest-path "$app/Cargo.toml"
"$cargo" build --locked --manifest-path "$app/Cargo.toml" --target-dir "$target" $release

profile=debug
if [ -n "$release" ]; then
    profile=release
fi
binary="$target/$profile/demo"
if [ -f "$binary.exe" ]; then binary="$binary.exe"; fi
if [ ! -x "$binary" ]; then
    echo "missing binary: $binary" >&2
    exit 1
fi

if [ "$snapshot" = yes ]; then
    shot="$work/demo.png"
    ZANT_SNAPSHOT="$shot" ZANT_SNAPSHOT_EXIT=1 ZANT_NO_MOTION=1 "$binary"
    if [ ! -s "$shot" ]; then
        echo "the app did not write a snapshot to $shot" >&2
        exit 1
    fi
    signature=$(od -An -tx1 -N8 "$shot" | tr -d ' \n')
    if [ "$signature" != "89504e470d0a1a0a" ]; then
        echo "$shot is not a PNG (signature $signature)" >&2
        exit 1
    fi
fi

# Compile the generated hot entry as a library too.
mkdir -p "$app/native/internal"
printf '%s\n' 'pub mod internal;' > "$app/native/helper.rs"
printf '%s\n' 'pub const VALUE: u32 = 1;' > "$app/native/internal/mod.rs"
printf '%s\n' 'zant::hot_app!();'  > "$app/hot.rs"
cat >> "$app/Cargo.toml" <<EOF

[lib]
path = "hot.rs"
crate-type = ["cdylib"]
EOF
"$cargo" check --locked --manifest-path "$app/Cargo.toml" --target-dir "$target" --lib $release

echo "scaffold/template-ts end-to-end: OK ($profile build)"
