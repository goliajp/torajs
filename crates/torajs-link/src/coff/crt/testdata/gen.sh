#!/bin/sh
# Regenerate the fixtures of the synthesized CRT, run from this
# directory: crt.obj, the reference the synthesized code is compared
# against, and pe_crt.obj, a program linked against nothing but what
# the link synthesizes. The first argument, if any, is the directory
# holding the LLVM tools.
set -eu
bin=${1:+$1/}
"${bin}llvm-mc" -triple=x86_64-pc-windows-msvc -filetype=obj crt.s -o crt.obj
"${bin}clang" --target=x86_64-pc-windows-msvc -O1 -g -gcodeview \
  -gno-codeview-command-line -fdebug-compilation-dir=. \
  -ffile-prefix-map="$PWD"=. -fno-builtin -c pe_crt.c -o pe_crt.obj
