#!/bin/bash
# regenerates the certificates read by tests/cert.rs with OpenSSL 4.1.0;
# the keys are made fresh, so the bytes differ from the committed files
set -euo pipefail
cd "$(dirname "$0")"
rm -f *.der *.key *.csr
for k in root inter leaf; do
  openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out $k.key
done
# root: self-signed, notAfter 2051 so it is a GeneralizedTime
openssl req -x509 -new -key root.key -subj "/CN=Test Root" -set_serial 1 \
  -not_before 20260101000000Z -not_after 20510101000000Z \
  -config ext.cnf -extensions root -outform DER -out root.der
openssl req -new -key inter.key -subj "/CN=Test Intermediate" -config ext.cnf -out inter.csr
openssl x509 -req -in inter.csr -CA root.der -CAkey root.key -set_serial 2 \
  -not_before 20260101000000Z -not_after 20360101000000Z \
  -extfile ext.cnf -extensions inter -outform DER -out inter.der
openssl req -new -key leaf.key -subj "/CN=leaf.example.com" -config ext.cnf -out leaf.csr
for s in leaf client empty_eku crit_unknown noncrit_unknown; do
  openssl x509 -req -in leaf.csr -CA inter.der -CAkey inter.key -set_serial 3 \
    -not_before 20260101000000Z -not_after 20270101000000Z \
    -extfile ext.cnf -extensions $s -outform DER -out $s.der
done
# version 1: no extensions at all
openssl req -x509 -x509v1 -new -key leaf.key -subj "/CN=v1" -set_serial 4 \
  -not_before 20260101000000Z -not_after 20270101000000Z \
  -config ext.cnf -outform DER -out v1.der

# openssl x509 replaces a repeated extension and always copies the signature
# algorithm: these two are built from the description in tbs.cnf, the tbs
# signed alone and the certificate generated again around the signature
POINT=$(openssl pkey -in leaf.key -pubout -outform DER | tail -c 65 | xxd -p -c 256)
export POINT
build() { # name second-extension outer-algorithm-section
  export SECOND=$2
  { echo 'asn1 = SEQUENCE:tbs'; cat tbs.cnf; } > tbs_only.cnf
  openssl asn1parse -genconf tbs_only.cnf -noout -out $1.tbs
  openssl dgst -sha256 -sign inter.key -out $1.sig $1.tbs
  SIG=$(xxd -p -c 256 $1.sig | tr -d '\n')
  export SIG
  { printf 'asn1 = SEQUENCE:cert\n[cert]\ntbs = SEQUENCE:tbs\nalg = SEQUENCE:%s\nsig = FORMAT:HEX,BITSTRING:${ENV::SIG}\n' $3; cat tbs.cnf; } > cert.cnf
  openssl asn1parse -genconf cert.cnf -noout -out $1.der
  rm -f $1.tbs $1.sig tbs_only.cnf cert.cnf
}
build dup eku sha256
build alg_mismatch ku sha384
rm -f *.key *.csr
