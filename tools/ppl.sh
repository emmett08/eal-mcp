#!/bin/sh
# Generate the standalone PPL/1 front end with the same JAR as the grammar checks.
set -eu

caller=$PWD
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
case "${ANTLR4RUST_JAR:-}" in
    ""|/*) ;;
    *) ANTLR4RUST_JAR=$caller/$ANTLR4RUST_JAR ;;
esac
cd "$root"
. ./tools/antlr4rust-jar.sh

java -jar "$jar" -Werror -encoding UTF-8 -Dlanguage=Java -visitor \
    -Xexact-output-dir -o "$temporary_dir" \
    grammar/ETOLexer.g4 grammar/ETOParser.g4 grammar/EJL.g4 grammar/PPL.g4
javac -encoding UTF-8 -cp "$jar" -d "$temporary_dir" \
    "$temporary_dir"/*.java examples/eto/ETOReferences.java \
    examples/ejl/EJLReferences.java examples/ppl/*.java

# Keep file operands relative to the caller. Leave the cleanup trap in the parent.
case "$jar" in /*) ;; *) jar=$root/$jar ;; esac
case "$temporary_dir" in /*) ;; *) temporary_dir=$root/$temporary_dir ;; esac
(cd "$caller" && PPL_CLASSPATH="$temporary_dir:$jar" python3 -B "$root/tools/ppl/main.py" "$@")
