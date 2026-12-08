#!/bin/bash
# regenerates the certificates read by tests/document_signing.rs with
# OpenSSL 4.1.1; the keys are made fresh, so the bytes differ from the
# committed files. The intermediates share one subject and key, and so do
# the leaves, so each leaf chains through whichever intermediate a test
# passes: only the extended key usage differs. The CA certificates start in
# 2019 so that the expired leaf, valid during 2020, still chains.
set -euo pipefail
cd "$(dirname "$0")"
rm -f -- *.der *.key *.csr
for k in root inter leaf; do
  openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out $k.key
done
openssl req -x509 -new -key root.key -subj "/CN=Document Signing Root" -set_serial 1 \
  -not_before 20190101000000Z -not_after 20510101000000Z \
  -config ext.cnf -extensions root -outform DER -out root.der
openssl req -new -key inter.key -subj "/CN=Document Signing Intermediate" -config ext.cnf -out inter.csr
for s in inter_none inter_any inter_email inter_docsign inter_adobe inter_ms inter_server; do
  openssl x509 -req -in inter.csr -CA root.der -CAkey root.key -set_serial 2 \
    -not_before 20190101000000Z -not_after 20360101000000Z \
    -extfile ext.cnf -extensions $s -outform DER -out $s.der
done
openssl req -new -key leaf.key -subj "/CN=Document Signer/emailAddress=signer@example.com" \
  -config ext.cnf -out leaf.csr
for s in leaf_none leaf_any leaf_email leaf_docsign leaf_adobe leaf_ms leaf_server \
  leaf_client leaf_code leaf_timestamp leaf_server_email; do
  openssl x509 -req -in leaf.csr -CA inter_none.der -CAkey inter.key -set_serial 3 \
    -not_before 20260101000000Z -not_after 20270101000000Z \
    -extfile ext.cnf -extensions $s -outform DER -out $s.der
done
openssl x509 -req -in leaf.csr -CA inter_none.der -CAkey inter.key -set_serial 4 \
  -not_before 20200101000000Z -not_after 20210101000000Z \
  -extfile ext.cnf -extensions leaf_expired -outform DER -out leaf_expired.der
rm -f -- *.key *.csr
