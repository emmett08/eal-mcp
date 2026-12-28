# Source from the repository root with set -eu. Both commands use the same
# pinned generator, checksum and temporary directory lifetime.
. ./tools/antlr4rust.env
cache_dir=${XDG_CACHE_HOME:-$HOME/.cache}/eal-mcp
jar=${ANTLR4RUST_JAR:-$cache_dir/antlr4rust-$ANTLR4RUST_VERSION.jar}
temporary_dir=$(mktemp -d)
trap 'rm -rf "$temporary_dir"' EXIT HUP INT TERM

if [ ! -f "$jar" ]; then
    mkdir -p "$cache_dir"
    curl --fail --location --silent --show-error --retry 3 \
        "$ANTLR4RUST_URL" -o "$temporary_dir/generator.jar"
    printf '%s  %s\n' "$ANTLR4RUST_SHA256" "$temporary_dir/generator.jar" | sha256sum --check --status
    cp "$temporary_dir/generator.jar" "$jar"
fi
printf '%s  %s\n' "$ANTLR4RUST_SHA256" "$jar" | sha256sum --check --status
