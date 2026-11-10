#!/bin/sh
# Regenerate the PE link fixture with LLVM's clang and llvm-dlltool,
# run from this directory: two x64 MSVC objects and an import library
# for three kernel32 functions. The first argument, if any, is the
# directory holding the LLVM tools.
set -eu
bin=${1:+$1/}
for f in a b; do
  "${bin}clang" --target=x86_64-pc-windows-msvc -O1 -g -gcodeview \
    -gno-codeview-command-line -fdebug-compilation-dir=. \
    -ffile-prefix-map="$PWD"=. -ffunction-sections -fdata-sections \
    -c "pe_link_$f.cpp" -o "pe_link_$f.obj"
done
printf 'LIBRARY kernel32.dll\nEXPORTS\nExitProcess\nGetTickCount\nGetStdHandle\n' >kernel32.def
"${bin}llvm-dlltool" -m i386:x86-64 -d kernel32.def -l kernel32.lib
rm kernel32.def
