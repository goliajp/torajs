"""Write dlls.txt, the DLL of every Windows API function a PE link may
import by a bare `__imp_` name: each `link!` line and each
`extern "system"` block under a `link(name = ...)` attribute in the
standard library sources of the toolchains given (their `library`
directories), and in this repository's crates. One `<dll> <name>` line
per function, the name the DLL exports.

    python3 dlls.py ~/.rustup/toolchains/<nightly>/lib/rustlib/src/rust/library ...
"""
import os
import re
import sys

# std compiles backtrace/src in through a #[path] module
LIB_DIRS = ['std/src', 'backtrace/src', 'core/src', 'alloc/src', 'panic_abort/src',
            'unwind/src']
LINK = re.compile(r'link!\(\s*"([^"]+)"\s+"[^"]+"\s+(?:"([^"]+)"\s+)?fn\s+(\w+)')
EXTERN = re.compile(r'extern\s+"system"\s*\{')
LINK_ATTR = re.compile(r'link\(\s*name\s*=\s*"([^"]+)"')
FN = re.compile(r'(?:#\[link_name\s*=\s*"([^"]+)"\]\s*)?'
                r'(?:pub(?:\([^)]*\))?\s+)?(?:safe\s+|unsafe\s+)?fn\s+(\w+)')


def dll(name):
    name = name.lower()
    return name if name.endswith('.dll') else name + '.dll'


def add(out, d, name, where):
    if out.setdefault(name, d) != d:
        sys.exit(f'dlls.py: {name} is bound to {out[name]} and {d} ({where})')


def scan(text, out, where):
    for m in LINK.finditer(text):
        add(out, dll(m.group(1)), m.group(2) or m.group(3), where)
    for m in EXTERN.finditer(text):
        head = text[:m.start()]
        cut = max(head.rfind(';'), head.rfind('}'))
        attrs = LINK_ATTR.findall(head[cut + 1:])
        if not attrs:
            continue
        depth, end = 0, m.end() - 1
        while True:
            depth += {'{': 1, '}': -1}.get(text[end], 0)
            if depth == 0:
                break
            end += 1
        for f in FN.finditer(text[m.end():end]):
            add(out, dll(attrs[-1]), f.group(1) or f.group(2), where)


def walk(root, out):
    if not os.path.isdir(root):
        sys.exit(f'dlls.py: no directory {root}')
    for top, dirs, files in os.walk(root):
        dirs.sort()
        for f in sorted(files):
            if f.endswith('.rs'):
                path = os.path.join(top, f)
                scan(open(path, encoding='utf-8').read(), out, path)


def main():
    out = {}
    for lib in sys.argv[1:]:
        for d in LIB_DIRS:
            walk(os.path.join(lib, d), out)
    here = os.path.dirname(os.path.abspath(__file__))
    crates = os.path.normpath(os.path.join(here, '../../../../'))
    for c in sorted(os.listdir(crates)):
        if os.path.isdir(os.path.join(crates, c, 'src')):
            walk(os.path.join(crates, c, 'src'), out)
    with open(os.path.join(here, 'dlls.txt'), 'w') as f:
        for name, d in sorted(out.items(), key=lambda kv: (kv[1], kv[0])):
            f.write(f'{d} {name}\n')


main()
