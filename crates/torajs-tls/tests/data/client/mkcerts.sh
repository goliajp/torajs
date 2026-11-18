#!/bin/sh
# client certificates for the torajs-tls server's client authentication tests
set -e
D="$1"
mkdir -p "$D"
cd "$D"
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out ca.key 2>/dev/null
openssl req -x509 -new -key ca.key -sha256 -days 7300 -subj "/CN=torajs-tls client test root" \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" -out ca.pem
cat > int.ext <<EOF
basicConstraints=critical,CA:TRUE,pathlen:0
keyUsage=critical,keyCertSign,cRLSign
EOF
cat > client.ext <<EOF
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=clientAuth
EOF
cat > server.ext <<EOF
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
EOF
cat > keyenc.ext <<EOF
basicConstraints=critical,CA:FALSE
keyUsage=critical,keyEncipherment
extendedKeyUsage=clientAuth
EOF
# issue <name> <key> <ext> <ca cert> <ca key>
issue() {
  openssl req -new -key "$2" -subj "/CN=$1" -out "$1.csr"
  openssl x509 -req -in "$1.csr" -CA "$4" -CAkey "$5" -set_serial "0x$(openssl rand -hex 8)" \
    -sha256 -days 7000 -extfile "$3" -out "$1.pem" 2>/dev/null
  openssl x509 -in "$1.pem" -outform DER -out "$1.crt.der"
}
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out int.key 2>/dev/null
issue int int.key int.ext ca.pem ca.key
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out p256.key 2>/dev/null
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-384 -out p384.key 2>/dev/null
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out rsa2048.key 2>/dev/null
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-521 -out p521.key 2>/dev/null
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:1024 -out rsa1024.key 2>/dev/null
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:8192 -out rsa8192.key 2>/dev/null
openssl genpkey -algorithm RSA-PSS -pkeyopt rsa_keygen_bits:2048 -out pss.key 2>/dev/null
issue p256 p256.key client.ext ca.pem ca.key
issue p384 p384.key client.ext ca.pem ca.key
issue rsa2048 rsa2048.key client.ext ca.pem ca.key
issue server-eku p256.key server.ext ca.pem ca.key
issue p521 p521.key client.ext ca.pem ca.key
issue rsa1024 rsa1024.key client.ext ca.pem ca.key
issue rsa8192 rsa8192.key client.ext ca.pem ca.key
issue pss pss.key client.ext ca.pem ca.key
issue keyenc p256.key keyenc.ext ca.pem ca.key
issue via-int p256.key client.ext int.pem int.key
openssl x509 -in ca.pem -outform DER -out ca.crt.der
for k in p256 p384 rsa2048; do
  openssl pkcs8 -topk8 -nocrypt -in $k.key -outform DER -out $k.key.der
done
openssl verify -CAfile ca.pem p256.pem p384.pem rsa2048.pem server-eku.pem p521.pem rsa1024.pem rsa8192.pem pss.pem keyenc.pem
openssl verify -CAfile ca.pem -untrusted int.pem via-int.pem
rm -f ./*.csr ./*.ext ./*.pem ./*.key ./*.srl
ls -la ./*.der
