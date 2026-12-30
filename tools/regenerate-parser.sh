#!/bin/sh
# Regenerate EAL/4 recognisers. Check standalone grammars in temporary directories.
set -eu

project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$project_root"

check=false
case "${1:-}" in
    --check) check=true; shift ;;
    "") ;;
    *) echo "usage: tools/regenerate-parser.sh [--check]" >&2; exit 2 ;;
esac
[ "$#" -eq 0 ] || { echo "unexpected arguments" >&2; exit 2; }

. ./tools/antlr4rust-jar.sh

output_dir=$temporary_dir/generated
mkdir -p "$output_dir"
# antlr4rust 0.6.0 emits EALListener references even with -no-listener.
java -jar "$jar" -Dlanguage=Rust -visitor -Xexact-output-dir \
    -o "$output_dir" grammar/EAL.g4

generated_dir=crates/eal-parser/src/generated
if "$check"; then
    diff -rq "$generated_dir" "$output_dir"
    echo "Generated parser matches the pinned grammar and generator."

    # Keep standalone recognisers out of the EAL/4 module.
    for target in Rust Java; do
        java -jar "$jar" -Werror -encoding UTF-8 -Dlanguage="$target" -visitor \
            -Xexact-output-dir -o "$temporary_dir/$target" \
            grammar/ETOLexer.g4 grammar/ETOParser.g4 grammar/EJL.g4 grammar/J0.g4 grammar/PPL.g4
    done
    # Exercise the generated grammars with the runtime in the pinned JAR.
    javac -encoding UTF-8 -cp "$jar" -d "$temporary_dir/Java" \
        "$temporary_dir/Java"/*.java examples/eto/*.java tests/ETOGrammarTest.java tests/EJLCompanionTest.java \
        examples/ejl/*.java tests/EJLGrammarTest.java tests/J0ModelTest.java tests/J0EvaluationTest.java \
        examples/ppl/*.java tests/PPLGrammarTest.java
    java -cp "$temporary_dir/Java:$jar" ETOGrammarTest
    java -cp "$temporary_dir/Java:$jar" EJLCompanionTest
    java -cp "$temporary_dir/Java:$jar" EJLGrammarTest
    java -cp "$temporary_dir/Java:$jar" J0ModelTest
    java -cp "$temporary_dir/Java:$jar" J0EvaluationTest
    java -cp "$temporary_dir/Java:$jar" PPLGrammarTest
    PYTHONPATH=tools/ppl PPL_CLASSPATH="$temporary_dir/Java:$jar" \
        python3 -B -m unittest discover -s tests/ppl
else
    mkdir -p "$generated_dir"
    cp "$output_dir"/* "$generated_dir"/
    echo "Regenerated parser with antlr4rust $ANTLR4RUST_VERSION."
fi
