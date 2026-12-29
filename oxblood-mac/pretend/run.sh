#!/bin/sh
# Runs cargo with the renderer for macOS on Linux, linked with the pretend Metal in pretend.cpp:
#
#   oxblood-mac/pretend/run.sh test -p oxblood-mac
#   oxblood-mac/pretend/run.sh run -p oxblood-pictures -- FOLDER
#
# Needs clang 19 or newer on an x86-64, for #embed and half floats. CXX says which.
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
# Not cargo's usual folder, because all of it is built with other flags
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}/pretend"
mkdir -p "$CARGO_TARGET_DIR"

# What custom_tail.metal becomes for the shaders of oxblood-pictures, which are compiled as C++
for n in rings pane; do
    awk '
        FNR == 1 { file++ }
        file == 1 && /struct Params/ { inside = 1; next }
        file == 1 && /^}/ { inside = 0 }
        file == 1 && inside {
            sub(/\/\/.*/, ""); sub(/;.*/, ""); kind = $1; sub(/^ *[A-Za-z0-9]+ /, "")
            floats = kind == "Color" ? 4 : kind == "float" ? 1 : substr(kind, 6) + 0
            many = split($0, names, /, */)
            for (i = 1; i <= many; i++) {
                if (at % 4 + floats > 4) at = (int(at / 4) + 1) * 4
                lines = lines "    u." names[i] " = numbers(" int(at / 4) ")." substr("xyzw", at % 4 + 1, floats) ";\n"
                at += floats
            }
        }
        file == 2 && /\/\/@/ { printf "%s", lines; next }
        file == 2
    ' "$root/oxblood-pictures/shaders/$n.hlsl" "$here/../shaders/custom_tail.metal" > "$CARGO_TARGET_DIR/custom_tail_$n.inc"
done

"${CXX:=$(command -v clang++ || echo /home/linuxbrew/.linuxbrew/bin/clang++)}" -std=c++20 -O2 -fPIC -Wall -Wno-unknown-attributes -Wno-c23-extensions -Wno-unused-function \
    -I "$here" -I "$CARGO_TARGET_DIR" --embed-dir="$CARGO_TARGET_DIR" \
    -c "$here/pretend.cpp" -o "$CARGO_TARGET_DIR/pretend.o"

export RUSTFLAGS="$RUSTFLAGS --cfg oxblood_pretend -C link-arg=$CARGO_TARGET_DIR/pretend.o -C link-arg=-lstdc++"
exec cargo "$@"
