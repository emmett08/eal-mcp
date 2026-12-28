#!/bin/sh
# Run the standalone non-factive J0 model checker. All generated files are temporary.
set -eu
if [ "$#" -ne 3 ]; then
    echo 'usage: sh tools/evaluate-ejl.sh FILE.ejl MODEL.j0 CATALOGUE' >&2
    exit 2
fi
caller=$PWD
cd "$(dirname "$0")/.."
. ./tools/antlr4rust-jar.sh
java -jar "$jar" -Werror -encoding UTF-8 -Dlanguage=Java -visitor \
    -Xexact-output-dir -o "$temporary_dir" grammar/EJL.g4 grammar/J0.g4
javac -encoding UTF-8 -cp "$jar" -d "$temporary_dir" \
    "$temporary_dir"/*.java examples/ejl/*.java
(cd "$caller" && java -cp "$temporary_dir:$jar" J0Evaluation "$@")
