#!/bin/sh
# POSIX offline symbol and manifest verifier for Go, Rust, and Java (Lite).
set -eu

if [ "$#" -lt 1 ]; then
    echo "usage: find-sym.sh <target_path> [deps_path...]" >&2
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

check_file() {
    file="$1"
    shift

    case "$file" in
        *.rs)
            dir=$(dirname "$file")
            manifest=""
            if [ -f "$dir/Cargo.toml" ]; then
                manifest="$dir/Cargo.toml"
            elif [ -f "$dir/../Cargo.toml" ]; then
                manifest="$dir/../Cargo.toml"
            fi
            if [ -n "$manifest" ]; then
                lineno=0
                while IFS= read -r line || [ -n "$line" ]; do
                    lineno=$((lineno + 1))
                    case "$line" in
                        use\ *::*)
                            crate_name=$(printf '%s' "$line" | sed 's/^[[:space:]]*use[[:space:]]*//; s/::.*//; s/[[:space:]]*//g')
                            case "$crate_name" in
                                std|core|alloc|crate|self|super) ;;
                                *)
                                    if ! grep -Eq "^[[:space:]]*${crate_name}[[:space:]]*=" "$manifest" 2>/dev/null; then
                                        echo "$file:$lineno: SK016-R06 crate '$crate_name' is not declared in $manifest"
                                        has_error=1
                                    fi
                                    ;;
                            esac
                            ;;
                    esac
                done < "$file"
            fi
            ;;
    esac

    lineno=0
    while IFS= read -r line || [ -n "$line" ]; do
        lineno=$((lineno + 1))
        call_sym=$(printf '%s' "$line" | sed -n 's/.*\b\([A-Za-z0-9_][A-Za-z0-9_]*\(\.\|::\)[A-Za-z0-9_][A-Za-z0-9_]*\)(.*/\1/p')
        if [ -n "$call_sym" ]; then
            sym_name=$(printf '%s' "$call_sym" | sed 's/.*::\(.*\)/\1/; s/.*\.\(.*\)/\1/')
            if [ "$#" -eq 0 ]; then
                echo "$file:$lineno: SK016-R07 unresolved symbol '$call_sym' (no dependency sources provided)"
            else
                found=0
                for dep_dir in "$@"; do
                    if grep -R -q -E "(func|fn|public|void|int|boolean|String).*\b${sym_name}\b" "$dep_dir" 2>/dev/null; then
                        found=1
                        break
                    fi
                done
                if [ "$found" -eq 0 ]; then
                    echo "$file:$lineno: SK016-R01 symbol '$call_sym' was not found in provided dependency sources"
                    has_error=1
                fi
            fi
        fi
    done < "$file"
}

if [ -f "$target" ]; then
    check_file "$target" "$@"
else
    for src_file in $(find "$target" -type f \( -name '*.go' -o -name '*.rs' -o -name '*.java' \) | sort); do
        check_file "$src_file" "$@"
    done
fi

if [ "$has_error" -ne 0 ]; then
    exit 1
fi
exit 0
