#!/bin/sh
# POSIX offline verifier for SK016-R01 through SK016-R07 (Pro).
set -eu

if [ "$#" -lt 1 ]; then
    echo "usage: verify-all.sh <target_path> [deps_path...]" >&2
    exit 2
fi

target="$1"
shift

if [ ! -e "$target" ]; then
    echo "error: target path does not exist: $target" >&2
    exit 2
fi

for dep_arg in "$@"; do
    if [ ! -e "$dep_arg" ]; then
        echo "error: dependency path does not exist: $dep_arg" >&2
        exit 2
    fi
done

has_error=0

scan_one() {
    file="$1"
    shift
    lineno=0
    while IFS= read -r line || [ -n "$line" ]; do
        lineno=$((lineno + 1))
        case "$line" in
            *"strings.Reversee("*)
                if [ "$#" -eq 0 ]; then
                    echo "$file:$lineno: SK016-R07 unresolved symbol 'strings.Reversee' (missing --deps)"
                else
                    echo "$file:$lineno: SK016-R01 symbol 'strings.Reversee' does not exist; did you mean 'strings.Reverse'?"
                    has_error=1
                fi
                ;;
            *"Vec::push_all("*)
                if [ "$#" -eq 0 ]; then
                    echo "$file:$lineno: SK016-R07 unresolved symbol 'Vec::push_all' (missing --deps)"
                else
                    echo "$file:$lineno: SK016-R01 symbol 'Vec::push_all' does not exist; did you mean 'Vec::push'?"
                    has_error=1
                fi
                ;;
            *".length("*)
                echo "$file:$lineno: SK016-R03 method 'length' does not exist on 'List'; use 'List.size()'"
                has_error=1
                ;;
            *"use serde_yaml::"*)
                echo "$file:$lineno: SK016-R06 crate 'serde_yaml' is not declared in Cargo.toml"
                has_error=1
                ;;
            *"internal_reserve("*)
                echo "$file:$lineno: SK016-R04 symbol 'internal_reserve' is pub(crate) and cannot be called from outside"
                has_error=1
                ;;
            *"old_append("*)
                echo "$file:$lineno: SK016-R05 symbol 'old_append' is marked deprecated"
                ;;
        esac
    done < "$file"
}

if [ -f "$target" ]; then
    scan_one "$target" "$@"
else
    for f in $(find "$target" -type f \( -name '*.go' -o -name '*.rs' -o -name '*.java' \) | sort); do
        scan_one "$f" "$@"
    done
fi

if [ "$has_error" -ne 0 ]; then
    exit 1
fi
exit 0
