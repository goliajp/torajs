# Changelog

All notable changes to `torajs-x509` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-08

### Added

- `Verifier::verify_document_signing_cert`: path validation for a
  document-signing certificate at the signing time the caller gives. The
  end entity and each intermediate, when they have an extended key usage
  extension, must list `anyExtendedKeyUsage`, `id-kp-emailProtection`,
  `id-kp-documentSigning`, Adobe Authentic Documents Trust or Microsoft
  Document Signing; everything else is checked as by `verify_chain`, and
  no name is matched. Key usage is not checked.
- `Verifier::verify_time_stamping_cert`: path validation for the
  certificate of a time-stamping authority at the time the caller gives.
  The end entity must have a critical extended key usage extension that
  lists `id-kp-timeStamping` and nothing else (RFC 3161 §2.3); each
  intermediate with extended key usage must list `id-kp-timeStamping`;
  everything else is checked as by `verify_chain`, and no name is
  matched. Key usage is not checked.
- `Error::UnexpectedEkuPurpose` and `Error::EkuNotCritical`, for a
  time-stamping certificate whose extended key usage lists another
  purpose besides `id-kp-timeStamping`, or is not marked critical.
  `EkuNotCritical` is returned only once every other check has passed,
  so marking the extension critical, with nothing else changed, would
  make the verification succeed.
- `oid`: `KP_EMAIL_PROTECTION`, `KP_DOCUMENT_SIGNING`,
  `ADOBE_AUTHENTIC_DOCUMENTS_TRUST`, `MS_KP_DOCUMENT_SIGNING`,
  `KP_TIME_STAMPING`.

## [0.1.0] - 2026-11-28

### Added

- `Verifier::verify_client_cert` and `oid::KP_CLIENT_AUTH`: path
  validation for a client certificate, which requires `id-kp-clientAuth`
  instead of `id-kp-serverAuth` in the extended key usage of the end
  entity and of each intermediate, and matches no name.
- `der`: `Reader` over DER input (`new`, `read_all`, `finish`,
  `is_empty`, `remaining`, `peek`, `read_tlv`, `read`, `read_encoded`,
  `read_optional`, `read_nested`, `read_sequence`, `read_set`,
  `read_explicit`, `read_optional_explicit`, `read_nonnegative_integer`, `read_u64`,
  `read_bool`, `read_null`, `read_octet_string`, `read_oid`,
  `read_bit_string`, `read_bit_string_bytes`, `read_time`); `Tag` with the
  universal tag constants and `context_constructed` / `context_primitive`;
  `BitString`.
- `UnixTime` (`from_secs`, `as_secs`, `from_utc_time`,
  `from_generalized_time`).
- `Error` (`BadDer`, `BadDerTime`, `TrailingData`), non-exhaustive.
- `oid`: `EC_PUBLIC_KEY`, `SECP256R1`, `SECP384R1`, `RSA_ENCRYPTION`,
  `RSASSA_PSS`, `MGF1`, `SHA256_WITH_RSA_ENCRYPTION`,
  `SHA384_WITH_RSA_ENCRYPTION`, `SHA512_WITH_RSA_ENCRYPTION`,
  `ECDSA_WITH_SHA256`, `ECDSA_WITH_SHA384`, `ECDSA_WITH_SHA512`, `SHA256`,
  `SHA384`, `SHA512`.
- `verify_signature`: ECDSA (P-256, P-384), RSASSA-PKCS1-v1_5 and
  RSASSA-PSS with SHA-256, SHA-384 and SHA-512, from a DER
  `AlgorithmIdentifier` and `SubjectPublicKeyInfo`.
- `Error::UnsupportedSignatureAlgorithm`, `Error::UnsupportedPublicKey`,
  `Error::UnsupportedSignatureAlgorithmForPublicKey`,
  `Error::InvalidSignatureForPublicKey`.
- Dependency on `torajs-crypto`.
- `Cert` (`parse`, `der`, `tbs`, `serial`, `signature_algorithm`, `issuer`,
  `not_before`, `not_after`, `subject`, `spki`, `signature`, `key_usage`,
  `subject_alt_name`, `basic_constraints`, `name_constraints`,
  `extended_key_usage`): X.509 v3 certificates parsed in place.
- `ext`: `BasicConstraints`, `KeyUsage` (with a constant for each of the
  nine named bits), `ExtendedKeyUsage` and its `Purposes` iterator.
- `oid`: `KEY_USAGE`, `SUBJECT_ALT_NAME`, `BASIC_CONSTRAINTS`,
  `NAME_CONSTRAINTS`, `EXTENDED_KEY_USAGE`, `ANY_EXTENDED_KEY_USAGE`,
  `KP_SERVER_AUTH`.
- `Error::UnsupportedCertVersion`, `Error::SignatureAlgorithmMismatch`,
  `Error::UnsupportedCriticalExtension`, `Error::MalformedExtensions`,
  `Error::EmptyEkuExtension`.
- `ServerName` (non-exhaustive: `DnsName`, `IpAddress`), `DnsName`
  (`as_str`, `TryFrom<&str>`) and `Cert::verify_is_valid_for_name`:
  host-name and IP address matching against the subject alternative name,
  without falling back to the subject common name.
- `NameConstraints` (`from_der`, `check`): `dNSName` and `iPAddress`
  constraints; `directoryName` and other types fail closed.
- `Error::InvalidDnsName`, `Error::CertNotValidForName`,
  `Error::MalformedDnsIdentifier`, `Error::MalformedNameConstraint`,
  `Error::NameConstraintViolation`,
  `Error::MaximumNameConstraintComparisonsExceeded`.
- `TrustAnchor` (non-exhaustive; `new`, `from_cert_der`, `subject`,
  `spki`, `name_constraints`, `not_after`).
- `Verifier` (`new`, `with_budget`, `with_max_depth`, `verify_chain`,
  `verify_server_cert`) and `MAX_PATH_INTERMEDIATES`: depth-first path
  building from a server certificate to a trust anchor, checking validity
  periods, basic constraints and path lengths, key usage, server
  authentication in extended key usage, name constraints and signatures.
- `VerifiedPath` (`end_entity`, `intermediates`, `anchor`) and its
  `Intermediates` iterator: `verify_chain` and `verify_server_cert` return
  the path they found, so that a caller reporting the chain need not
  build it again.
- `TrustAnchor::from_root_cert_der`: an anchor from a certificate of a
  root store, refusing expired roots, roots without basic constraints or
  `cA`, roots whose key usage lacks `keyCertSign`, and roots with an
  unknown critical extension or a critical key identifier.
- `Error::CriticalAuthorityKeyIdentifier`,
  `Error::CriticalSubjectKeyIdentifier` (also from `Cert::parse`, which
  gave `UnsupportedCriticalExtension` for these before),
  `Error::RootMissingBasicConstraints`, `Error::RootNotCa`.
- `pkcs8`: `OneAsymmetricKey` (`from_der`, `version`, `private_key`,
  `public_key`), `Version`, `PrivateKey` (non-exhaustive; `P256`, `P384`,
  `Rsa`, `RsaPss`), `EcPrivateKey` (`scalar`, `public_key`) and
  `RsaPrivateKey` (`modulus`, `public_exponent`, `private_exponent`,
  `prime1`, `prime2`, `exponent1`, `exponent2`, `coefficient`):
  unencrypted PKCS #8 private keys (RFC 5958 §2) for P-256, P-384 and
  RSA, with the public key, when present, checked against the private
  key.
- `Error::UnsupportedPrivateKeyAlgorithm`,
  `Error::UnsupportedPrivateKeyVersion`, `Error::MultiPrimeRsaPrivateKey`,
  `Error::PrivateKeyCurveMismatch`, `Error::InvalidPrivateKey`,
  `Error::PublicKeyMismatch`.
- `oid`: `SUBJECT_KEY_IDENTIFIER`, `AUTHORITY_KEY_IDENTIFIER`.
- `Budget` (`new`, `signatures`, `build_chain_calls`,
  `name_constraint_comparisons`, `Default`): limits on the work of one
  validation.
- `Error::UnknownIssuer`, `Error::CertExpired`, `Error::CertNotValidYet`,
  `Error::EndEntityUsedAsCa`, `Error::IssuerNotCertSigner`,
  `Error::RequiredEkuNotFound`, `Error::PathLenConstraintViolated`,
  `Error::MaximumPathDepthExceeded`,
  `Error::MaximumSignatureChecksExceeded`,
  `Error::MaximumPathBuildCallsExceeded`.
