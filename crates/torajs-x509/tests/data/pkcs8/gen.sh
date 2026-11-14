#!/bin/bash
# regenerates the PKCS #8 keys read by tests/pkcs8.rs with OpenSSL 4.1.0;
# the keys are made fresh, so the bytes differ from the committed files
set -euo pipefail
cd "$(dirname "$0")"
rm -f *.der
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -outform DER -out p256.der
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-384 -outform DER -out p384.der
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -outform DER -out rsa2048.der
# no parameters: the key may sign with any RSASSA-PSS parameters
openssl genpkey -algorithm RSA-PSS -pkeyopt rsa_keygen_bits:2048 -outform DER -out rsa_pss.der
# parameters restrict the key to SHA-256, MGF1 over SHA-256, salt of 32 or more
openssl genpkey -algorithm RSA-PSS -pkeyopt rsa_keygen_bits:2048 \
  -pkeyopt rsa_pss_keygen_md:sha256 -pkeyopt rsa_pss_keygen_mgf1_md:sha256 \
  -pkeyopt rsa_pss_keygen_saltlen:32 -outform DER -out rsa_pss_sha256.der
openssl genpkey -algorithm ED25519 -outform DER -out ed25519.der
# a traditional SEC1 key and a PKCS #1 key wrapped by pkcs8 -topk8
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-384 -outform DER -out tmp.der
openssl ec -in tmp.der -inform DER -outform DER -out sec1.tmp
openssl pkcs8 -topk8 -nocrypt -inform DER -in sec1.tmp -outform DER -out p384_topk8.der
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -outform DER -out tmp.der
openssl rsa -in tmp.der -inform DER -traditional -outform DER -out pkcs1.tmp
openssl pkcs8 -topk8 -nocrypt -inform DER -in pkcs1.tmp -outform DER -out rsa2048_topk8.der
rm -f tmp.der *.tmp
