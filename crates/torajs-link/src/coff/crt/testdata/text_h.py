"""Print crt.obj's .text as a C header for harness.c: the bytes, each
global function's offset, and each relocation's site and target."""
import struct
import sys

b = open(sys.argv[1], 'rb').read()
_, nsec, _, psym, nsym, opt, _ = struct.unpack_from('<HHIIIHH', b, 0)
strtab = psym + nsym * 18


def name(raw):
    if raw[:4] == b'\0\0\0\0':
        at = strtab + struct.unpack_from('<I', raw, 4)[0]
        return b[at:b.index(b'\0', at)].decode()
    return raw.rstrip(b'\0').decode()


syms = {}
i = 0
while i < nsym:
    raw = b[psym + 18 * i:][:18]
    value, section, _, storage, aux = struct.unpack_from('<IhHBB', raw, 8)
    syms[i] = (name(raw[:8]), value, section, storage)
    i += 1 + aux
size, ptr, prel, _, nrel = struct.unpack_from('<IIIIH', b, 20 + opt + 16)
relocs = [struct.unpack_from('<IIH', b, prel + 10 * k) for k in range(nrel)]
defs = [(n, v) for n, v, s, c in syms.values() if s == 1 and c == 2]
print('static const unsigned char TEXT[] = {' + ','.join(map(str, b[ptr:ptr + size])) + '};')
print('static const struct { const char *n; unsigned off; } DEFS[] = {'
      + ','.join(f'{{"{n}",{v}}}' for n, v in defs) + '};')
print('static const struct { unsigned off; const char *n; } RELS[] = {'
      + ','.join(f'{{{o},"{syms[s][0]}"}}' for o, s, _ in relocs) + '};')
