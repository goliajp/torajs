#!/bin/bash
# regenerates the certificates read by tests/purpose.rs with OpenSSL 4.1.0;
# the keys are made fresh, so the bytes differ from the committed files.
# The intermediates share one subject and key, so each leaf chains through
# whichever of them a test passes: only the extended key usage differs.
set -euo pipefail
cd "$(dirname "$0")"
rm -f -- *.der *.key *.csr
for k in root inter leaf; do
  openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out $k.key
done
openssl req -x509 -new -key root.key -subj "/CN=Purpose Root" -set_serial 1 \
  -not_before 20260101000000Z -not_after 20510101000000Z \
  -config ext.cnf -extensions root -outform DER -out root.der
openssl req -new -key inter.key -subj "/CN=Purpose Intermediate" -config ext.cnf -out inter.csr
for s in inter_none inter_client inter_server inter_any; do
  openssl x509 -req -in inter.csr -CA root.der -CAkey root.key -set_serial 2 \
    -not_before 20260101000000Z -not_after 20360101000000Z \
    -extfile ext.cnf -extensions $s -outform DER -out $s.der
done
openssl req -new -key leaf.key -subj "/CN=client.example.com" -config ext.cnf -out leaf.csr
for s in leaf_none leaf_client leaf_server leaf_both leaf_any; do
  openssl x509 -req -in leaf.csr -CA inter_none.der -CAkey inter.key -set_serial 3 \
    -not_before 20260101000000Z -not_after 20270101000000Z \
    -extfile ext.cnf -extensions $s -outform DER -out $s.der
done
rm -f -- *.key *.csr
