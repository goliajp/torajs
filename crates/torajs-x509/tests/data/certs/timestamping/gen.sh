#!/bin/bash
# regenerates the certificates read by tests/time_stamping.rs with
# OpenSSL 4.1.1; the keys are made fresh, so the bytes differ from the
# committed files. The intermediates share one subject and key, and so do
# the leaves, so each leaf chains through whichever intermediate a test
# passes: only the extended key usage and its critical flag differ.
set -euo pipefail
cd "$(dirname "$0")"
rm -f -- *.der *.key *.csr
for k in root inter leaf; do
  openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out $k.key
done
openssl req -x509 -new -key root.key -subj "/CN=Time Stamping Root" -set_serial 1 \
  -not_before 20260101000000Z -not_after 20510101000000Z \
  -config ext.cnf -extensions root -outform DER -out root.der
openssl req -new -key inter.key -subj "/CN=Time Stamping Intermediate" -config ext.cnf -out inter.csr
for s in inter_none inter_ts inter_any inter_server; do
  openssl x509 -req -in inter.csr -CA root.der -CAkey root.key -set_serial 2 \
    -not_before 20260101000000Z -not_after 20360101000000Z \
    -extfile ext.cnf -extensions $s -outform DER -out $s.der
done
openssl req -new -key leaf.key -subj "/CN=Time Stamping Authority" -config ext.cnf -out leaf.csr
for s in leaf_ok leaf_noncrit leaf_extra leaf_extra_noncrit leaf_none leaf_any leaf_server; do
  openssl x509 -req -in leaf.csr -CA inter_none.der -CAkey inter.key -set_serial 3 \
    -not_before 20260101000000Z -not_after 20270101000000Z \
    -extfile ext.cnf -extensions $s -outform DER -out $s.der
done
rm -f -- *.key *.csr
