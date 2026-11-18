#!/bin/sh
# test certificates for the torajs-tls server tests
set -e
D="$1"
mkdir -p "$D"
cd "$D"
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out ca.key 2>/dev/null
openssl req -x509 -new -key ca.key -sha256 -days 7300 -subj "/CN=torajs-tls test root" \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" -out ca.pem
cat > leaf.ext <<EOF
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
subjectAltName=DNS:example.com
EOF
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out p256.key 2>/dev/null
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-384 -out p384.key 2>/dev/null
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out rsa2048.key 2>/dev/null
for k in p256 p384 rsa2048; do
  openssl req -new -key $k.key -subj "/CN=example.com" -out $k.csr
  openssl x509 -req -in $k.csr -CA ca.pem -CAkey ca.key -set_serial 0x$(openssl rand -hex 8) -sha256 -days 7000 -extfile leaf.ext -out $k.pem 2>/dev/null
  openssl x509 -in $k.pem -outform DER -out $k.crt.der
  openssl pkcs8 -topk8 -nocrypt -in $k.key -outform DER -out $k.key.der
done
openssl x509 -in ca.pem -outform DER -out ca.crt.der
# keys below the least RSA modulus a server takes, without certificates
for b in 1024 2047; do
  openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:$b -outform DER -out rsa$b.key.der 2>/dev/null
done
openssl verify -CAfile ca.pem p256.pem p384.pem rsa2048.pem
ls -la ./*.der
openssl x509 -in p256.pem -noout -dates
# a leaf without a key usage extension, under a root of its own so that
# the certificates above stay as they are
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out noku-ca.key 2>/dev/null
openssl req -x509 -new -key noku-ca.key -sha256 -days 7300 -subj "/CN=torajs-tls test root of a leaf without key usage" \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" -out noku-ca.pem
cat > noku.ext <<EOF
basicConstraints=critical,CA:FALSE
extendedKeyUsage=serverAuth
subjectAltName=DNS:example.com
EOF
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out noku.key 2>/dev/null
openssl req -new -key noku.key -subj "/CN=example.com" -out noku.csr
openssl x509 -req -in noku.csr -CA noku-ca.pem -CAkey noku-ca.key -set_serial 0x$(openssl rand -hex 8) -sha256 -days 7000 -extfile noku.ext -out noku.pem 2>/dev/null
openssl x509 -in noku.pem -outform DER -out noku.crt.der
openssl pkcs8 -topk8 -nocrypt -in noku.key -outform DER -out noku.key.der
openssl x509 -in noku-ca.pem -outform DER -out noku-ca.crt.der
openssl verify -CAfile noku-ca.pem noku.pem
