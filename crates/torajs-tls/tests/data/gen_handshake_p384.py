"""Independent oracle for a full TLS 1.3 handshake of the torajs-tls client
against a server written here: HelloRetryRequest to P-256, the SHA-384
suite, middlebox compatibility mode, a CertificateRequest answered by an
empty Certificate, ALPN and record_size_limit 64.

Shares no code with the crate: X25519, P-256, ECDSA and the key schedule
are written here over Python integers and hashlib/hmac. The key schedule
is first checked against RFC 8448 section 3. Prints a Rust data file.

Usage, from the crate directory:

    openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out p256.pem
    openssl req -new -x509 -key p256.pem -subj /CN=p256 -days 3650 -set_serial 1 \
        -addext basicConstraints=critical,CA:FALSE \
        -addext keyUsage=critical,digitalSignature -outform DER -out p256.der
    KEY=$(openssl ec -in p256.pem -outform DER | tail -c +8 | head -c 32 | xxd -p -c 32)
    python3 tests/data/gen_handshake_p384.py p256.der "$KEY" > tests/data/handshake_p384.rs

The key is new on every run, so the certificate and every message from
it on change with it; the checked-in data came from one such run.
"""
import hashlib
import hmac
import sys

# the key schedule
def hkdf_extract(h, salt, ikm):
    return hmac.new(salt or bytes(h().digest_size), ikm, h).digest()


def hkdf_expand(h, prk, info, n):
    out, t, i = b'', b'', 1
    while len(out) < n:
        t = hmac.new(prk, t + info + bytes([i]), h).digest()
        out += t
        i += 1
    return out[:n]


def label(h, secret, lab, ctx, n):
    full = b'tls13 ' + lab
    info = n.to_bytes(2, 'big') + bytes([len(full)]) + full + bytes([len(ctx)]) + ctx
    return hkdf_expand(h, secret, info, n)


def derive(h, secret, lab, th):
    return label(h, secret, lab, th, h().digest_size)


def schedule(h, ecdhe):
    L = h().digest_size
    early = hkdf_extract(h, b'', bytes(L))
    hs = hkdf_extract(h, derive(h, early, b'derived', h(b'').digest()), ecdhe)
    ms = hkdf_extract(h, derive(h, hs, b'derived', h(b'').digest()), bytes(L))
    return hs, ms


# RFC 8448 section 3
_hs, _ms = schedule(hashlib.sha256, bytes.fromhex(
    '8bd4054fb55b9d63fdfbacf9f04b9f0d35e6d63f537563efd46272900f89492d'))
assert _hs.hex() == '1dc826e93606aa6fdc0aadc12f741b01046aa6b99f691ed221a9f0ca043fbeac'
assert _ms.hex() == '18df06843d13a08bf2a449844c5f8a478001bc4d4c627984d5a41da8d0402919'

# X25519
P25519 = 2**255 - 19


def x25519(k, u):
    k = bytearray(k)
    k[0] &= 248
    k[31] &= 127
    k[31] |= 64
    k = int.from_bytes(k, 'little')
    x1 = int.from_bytes(u, 'little') & ((1 << 255) - 1)
    x2, z2, x3, z3, swap = 1, 0, x1, 1, 0
    for t in range(254, -1, -1):
        kt = (k >> t) & 1
        swap ^= kt
        if swap:
            x2, x3, z2, z3 = x3, x2, z3, z2
        swap = kt
        A = (x2 + z2) % P25519; AA = A * A % P25519
        B = (x2 - z2) % P25519; BB = B * B % P25519
        E = (AA - BB) % P25519
        C = (x3 + z3) % P25519; D = (x3 - z3) % P25519
        DA = D * A % P25519; CB = C * B % P25519
        x3 = (DA + CB) ** 2 % P25519
        z3 = x1 * (DA - CB) ** 2 % P25519
        x2 = AA * BB % P25519
        z2 = E * (AA + 121665 * E) % P25519
    if swap:
        x2, z2 = x3, z3
    return (x2 * pow(z2, P25519 - 2, P25519) % P25519).to_bytes(32, 'little')


# RFC 7748 section 5.2, first vector
assert x25519(bytes.fromhex('a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4'),
              bytes.fromhex('e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c')).hex() \
    == 'c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552'

# P-256
p = 2**256 - 2**224 + 2**192 + 2**96 - 1
n = 0xFFFFFFFF00000000FFFFFFFFFFFFFFFFBCE6FAADA7179E84F3B9CAC2FC632551
G = (0x6B17D1F2E12C4247F8BCE6E563A440F277037D812DEB33A0F4A13945D898C296,
     0x4FE342E2FE1A7F9B8EE7EB4A7C0F9E162BCE33576B315ECECBB6406837BF51F5)


def add(P, Q):
    if P is None:
        return Q
    if Q is None:
        return P
    if P[0] == Q[0] and (P[1] + Q[1]) % p == 0:
        return None
    if P == Q:
        l = (3 * P[0] * P[0] - 3) * pow(2 * P[1], -1, p) % p
    else:
        l = (Q[1] - P[1]) * pow(Q[0] - P[0], -1, p) % p
    x = (l * l - P[0] - Q[0]) % p
    return (x, (l * (P[0] - x) - P[1]) % p)


def mul(k, P):
    R = None
    for bit in bin(k)[2:]:
        R = add(R, R)
        if bit == '1':
            R = add(R, P)
    return R


def enc(P):
    return b'\x04' + P[0].to_bytes(32, 'big') + P[1].to_bytes(32, 'big')


def der_int(v):
    b = v.to_bytes((v.bit_length() + 8) // 8, 'big')
    return b'\x02' + bytes([len(b)]) + b


def ecdsa_sign(d, msg, k):
    e = int.from_bytes(hashlib.sha256(msg).digest(), 'big')
    r = mul(k, G)[0] % n
    s = pow(k, -1, n) * (e + r * d) % n
    body = der_int(r) + der_int(s)
    # self-check: verify
    w = pow(s, -1, n)
    Q = mul(d, G)
    X = add(mul(e * w % n, G), mul(r * w % n, Q))
    assert X[0] % n == r
    return b'\x30' + bytes([len(body)]) + body


# encoding
def u8(v): return bytes([v])
def u16(v): return v.to_bytes(2, 'big')
def u24(v): return v.to_bytes(3, 'big')
def v8(b): return u8(len(b)) + b
def v16(b): return u16(len(b)) + b
def v24(b): return u24(len(b)) + b
def ext(t, d): return u16(t) + v16(d)
def msg(t, body): return u8(t) + v24(body)


def h(s): return bytes.fromhex(s)


# inputs
CLIENT_RANDOM = bytes(range(0x10, 0x30))
SESSION_ID = bytes(range(0x40, 0x60))
X25519_PRIVATE = bytes(range(0x60, 0x80))
P256_SEED = bytes(range(0x80, 0xa0))
SERVER_RANDOM = bytes(range(0xa0, 0xc0))
SERVER_P256 = int.from_bytes(hashlib.sha256(b'server p256 key share').digest(), 'big') % n
COOKIE = b'cookie-42'
NAME = b'example.com'
ALPN = [b'h2', b'http/1.1']
CERT = open(sys.argv[1], 'rb').read()
CERT_KEY = int(sys.argv[2], 16)
SIGN_K = int.from_bytes(hashlib.sha256(b'ecdsa nonce').digest(), 'big') % n

SUITES = [0x1301, 0x1303, 0x1302]
GROUPS = [0x001d, 0x0017]
SCHEMES = [0x0403, 0x0503, 0x0804, 0x0805, 0x0806, 0x0401, 0x0501, 0x0601]
HRR_RANDOM = h('cf21ad74e59a6111be1d8c021e65b891c2a211167abb8c5e079e09e2c8a8339c')


def client_hello(group, public, cookie):
    exts = ext(0, v16(u8(0) + v16(NAME)))
    exts += ext(10, v16(b''.join(u16(g) for g in GROUPS)))
    exts += ext(51, v16(u16(group) + v16(public)))
    exts += ext(43, v8(u16(0x0304)))
    exts += ext(13, v16(b''.join(u16(s) for s in SCHEMES)))
    if cookie:
        exts += ext(44, v16(cookie))
    exts += ext(28, u16(0x4001))
    exts += ext(16, v16(b''.join(v8(a) for a in ALPN)))
    body = u16(0x0303) + CLIENT_RANDOM + v8(SESSION_ID)
    body += v16(b''.join(u16(s) for s in SUITES)) + v8(b'\x00') + v16(exts)
    return msg(1, body)


# the client's P-256 key, derived from the seed as the crate documents
prk = hmac.new(b'', P256_SEED, hashlib.sha256).digest()
i = 0
while True:
    cand = hmac.new(prk, b'torajs-tls client p256 key share' + bytes([i, 1]), hashlib.sha256).digest()
    client_p256 = int.from_bytes(cand, 'big')
    if 1 <= client_p256 < n:
        break
    i += 1

ch1 = client_hello(0x001d, x25519(X25519_PRIVATE, (9).to_bytes(32, 'little')), None)
hrr_exts = ext(43, u16(0x0304)) + ext(51, u16(0x0017)) + ext(44, v16(COOKIE))
hrr = msg(2, u16(0x0303) + HRR_RANDOM + v8(SESSION_ID) + u16(0x1302) + u8(0) + v16(hrr_exts))
ch2 = client_hello(0x0017, enc(mul(client_p256, G)), COOKIE)
server_pub = enc(mul(SERVER_P256, G))
sh_exts = ext(51, u16(0x0017) + v16(server_pub)) + ext(43, u16(0x0304))
sh = msg(2, u16(0x0303) + SERVER_RANDOM + v8(SESSION_ID) + u16(0x1302) + u8(0) + v16(sh_exts))

H = hashlib.sha384
ecdhe = mul(SERVER_P256, mul(client_p256, G))[0].to_bytes(32, 'big')
transcript = msg(254, H(ch1).digest()) + hrr + ch2 + sh
th = lambda: H(transcript).digest()
hs, ms = schedule(H, ecdhe)
c_hs = derive(H, hs, b'c hs traffic', th())
s_hs = derive(H, hs, b's hs traffic', th())

ee = msg(8, v16(ext(16, v16(v8(b'h2'))) + ext(28, u16(64))))
cr = msg(13, v8(b'') + v16(ext(13, v16(u16(0x0403)))))
cert = msg(11, v8(b'') + v24(v24(CERT) + v16(b'')))
transcript += ee + cr + cert
signed = b' ' * 64 + b'TLS 1.3, server CertificateVerify' + b'\x00' + th()
cv = msg(15, u16(0x0403) + v16(ecdsa_sign(CERT_KEY, signed, SIGN_K)))
transcript += cv
s_fin = msg(20, hmac.new(label(H, s_hs, b'finished', b'', 48), th(), H).digest())
transcript += s_fin
server_finished_hash = th()
c_ap = derive(H, ms, b'c ap traffic', server_finished_hash)
s_ap = derive(H, ms, b's ap traffic', server_finished_hash)
c_cert = msg(11, v8(b'') + v24(b''))
transcript += c_cert
c_fin = msg(20, hmac.new(label(H, c_hs, b'finished', b'', 48), th(), H).digest())


def rust(name, b):
    s = b.hex()
    if len(s) <= 64:
        return f'const {name}: &str = "{s}";'
    lines = [s[i:i + 64] for i in range(0, len(s), 64)]
    return f'const {name}: &str = "\\\n' + '\\\n'.join('    ' + l for l in lines) + '";'


out = [
    '// generated by an independent Python implementation of X25519, P-256,',
    '// ECDSA and the TLS 1.3 key schedule (hashlib and hmac only), whose key',
    '// schedule reproduces RFC 8448 section 3: tests/data/gen_handshake_p384.py;',
    '// see tests/connection_p384.rs',
    rust('CLIENT_RANDOM', CLIENT_RANDOM),
    rust('SESSION_ID', SESSION_ID),
    rust('X25519_PRIVATE', X25519_PRIVATE),
    rust('P256_SEED', P256_SEED),
    rust('CLIENT_HELLO_1', ch1),
    rust('HELLO_RETRY_REQUEST', hrr),
    rust('CLIENT_HELLO_2', ch2),
    rust('SERVER_HELLO', sh),
    rust('ENCRYPTED_EXTENSIONS', ee),
    rust('CERTIFICATE_REQUEST', cr),
    rust('CERTIFICATE', cert),
    rust('CERTIFICATE_VERIFY', cv),
    rust('SERVER_FINISHED', s_fin),
    rust('CLIENT_CERTIFICATE', c_cert),
    rust('CLIENT_FINISHED', c_fin),
]
for name, secret in [('SERVER_HS', s_hs), ('CLIENT_HS', c_hs), ('SERVER_AP', s_ap), ('CLIENT_AP', c_ap)]:
    out.append(rust(name + '_KEY', label(H, secret, b'key', b'', 32)))
    out.append(rust(name + '_IV', label(H, secret, b'iv', b'', 12)))
s_ap_1 = label(H, s_ap, b'traffic upd', b'', 48)
c_ap_1 = label(H, c_ap, b'traffic upd', b'', 48)
out.append(rust('SERVER_AP_1_KEY', label(H, s_ap_1, b'key', b'', 32)))
out.append(rust('SERVER_AP_1_IV', label(H, s_ap_1, b'iv', b'', 12)))
out.append(rust('CLIENT_AP_1_KEY', label(H, c_ap_1, b'key', b'', 32)))
out.append(rust('CLIENT_AP_1_IV', label(H, c_ap_1, b'iv', b'', 12)))
print('\n'.join(out))
