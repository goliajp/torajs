//! Client certificate authentication during the handshake (§4.3.2,
//! §4.4.2–§4.4.4): [`ClientCertVerifier`], the check of the client's
//! chain; [`ClientCheck`], that check with the time, the mode and the
//! signature schemes it is made with; and [`ClientAuth`], which a server
//! [`Connection`](super::Connection) is generic over.

pub(crate) mod sealed;

use torajs_x509::{Cert, UnixTime, Verifier};

use crate::conn::certificate::DEFAULT_MIN_RSA_BITS;
use crate::error::Error;
use crate::registry::SignatureScheme;
use crate::rejection::Rejection;

/// Decides whether the client's certificate chain authenticates the
/// client.
///
/// The handshake parses the client's end-entity certificate, checks that
/// TLS can use its key, then hands it, the other certificates in the
/// order the client sent them and the time of the
/// [`ClientCheck`] to this check (§4.4.2). An [`Err`] ends the
/// handshake: a [`Rejection`] made from an X.509 error with
/// [`Error::Certificate`] and the alert [`Error::alert`] gives for it,
/// one made with [`Rejection::with_alert`] with
/// [`Error::CertificateRejected`] and the alert it names, such as
/// `access_denied` for a valid certificate the server does not let in.
///
/// [`torajs_x509::Verifier`] implements it with path building to a set
/// of trust anchors and the `id-kp-clientAuth` purpose; a caller may
/// supply its own check instead:
///
/// ```
/// use torajs_tls::server::ClientCertVerifier;
/// use torajs_tls::{AlertDescription, Rejection};
/// use torajs_x509::{Cert, UnixTime, Verifier};
///
/// /// Accepts the chains `inner` accepts whose end-entity certificate
/// /// is one of `allowed`; refuses the others with `access_denied`.
/// struct Allowed<'a> {
///     inner: Verifier<'a>,
///     allowed: &'a [&'a [u8]],
/// }
///
/// impl ClientCertVerifier for Allowed<'_> {
///     fn verify_client_cert<'a>(
///         &self,
///         end_entity: &Cert<'a>,
///         intermediates: &[&'a [u8]],
///         now: UnixTime,
///     ) -> Result<(), Rejection> {
///         self.inner.verify_client_cert(end_entity, intermediates, now)?;
///         if self.allowed.contains(&end_entity.der()) {
///             return Ok(());
///         }
///         Err(Rejection::with_alert(AlertDescription::AccessDenied).expect("an error alert"))
///     }
/// }
/// ```
///
/// The certificates borrow the receive buffer and are gone once the
/// handshake moves on. A caller that wants the client's certificate
/// afterwards wraps its verifier and copies [`Cert::der`] into a buffer
/// of its own when the chain is accepted, as the second example of
/// [`ServerCertVerifier`](crate::client::ServerCertVerifier) does on the
/// client's side.
pub trait ClientCertVerifier {
    /// Checks `end_entity`, with `intermediates` available to build a
    /// path, at `now`.
    ///
    /// # Errors
    ///
    /// Why the chain is refused.
    fn verify_client_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<(), Rejection>;
}

impl ClientCertVerifier for Verifier<'_> {
    fn verify_client_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<(), Rejection> {
        Verifier::verify_client_cert(self, end_entity, intermediates, now)?;
        Ok(())
    }
}

impl<V: ClientCertVerifier + ?Sized> ClientCertVerifier for &V {
    fn verify_client_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<(), Rejection> {
        (**self).verify_client_cert(end_entity, intermediates, now)
    }
}

/// How a client's certificate chain is checked: by which
/// [`ClientCertVerifier`], at what time, whether a client that sends no
/// certificate is refused, which signature schemes the client may sign
/// with, and how small an RSA key may be. A server
/// [`Connection`](super::Connection) made with
/// [`with_client_check`](super::Connection::with_client_check) asks the
/// client for a certificate with it.
///
/// A client that sends a certificate the check refuses fails the
/// handshake in either mode: "optional" means only that a client may
/// send none (§4.4.2.4 lets the server choose).
///
/// ```
/// use torajs_tls::SignatureScheme;
/// use torajs_tls::server::ClientCheck;
/// use torajs_tls::torajs_x509::{UnixTime, Verifier};
///
/// let now = UnixTime::from_secs(1_800_000_000);
/// let check = ClientCheck::required(Verifier::new(&[]), now)
///     .with_signature_schemes(&[SignatureScheme::EcdsaSecp256r1Sha256])?
///     .with_min_rsa_bits(2048);
/// assert!(check.is_required());
/// assert_eq!(check.min_rsa_bits(), 2048);
/// # Ok::<(), torajs_tls::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientCheck<'c, V> {
    verifier: V,
    now: UnixTime,
    required: bool,
    signature_schemes: &'c [SignatureScheme],
    authorities: &'c [&'c [u8]],
    min_rsa_bits: u16,
}

impl<'c, V> ClientCheck<'c, V> {
    /// A check by `verifier` at `now` that refuses a client sending no
    /// certificate with `certificate_required`
    /// ([`Error::CertificateRequired`]). The schemes are
    /// [`SignatureScheme::DEFAULT`], the RSA floor 1024 bits.
    #[must_use]
    pub const fn required(verifier: V, now: UnixTime) -> Self {
        ClientCheck::with_mode(verifier, now, true)
    }

    /// A check by `verifier` at `now` that lets a client sending no
    /// certificate go on unauthenticated; otherwise as
    /// [`required`](Self::required).
    #[must_use]
    pub const fn optional(verifier: V, now: UnixTime) -> Self {
        ClientCheck::with_mode(verifier, now, false)
    }

    const fn with_mode(verifier: V, now: UnixTime, required: bool) -> Self {
        ClientCheck {
            verifier,
            now,
            required,
            signature_schemes: SignatureScheme::DEFAULT,
            authorities: &[],
            min_rsa_bits: DEFAULT_MIN_RSA_BITS,
        }
    }

    /// The schemes named in the `CertificateRequest`'s
    /// `signature_algorithms` and accepted in the client's
    /// `CertificateVerify`, most preferred first. With no
    /// `signature_algorithms_cert` sent, the list also tells the client
    /// which signatures its chain should carry (§4.2.3); the server does
    /// not hold the chain to it, which is the verifier's to judge.
    ///
    /// The `rsa_pkcs1_*` schemes may be listed for certificates, but a
    /// `CertificateVerify` signed with one is refused with
    /// `illegal_parameter` (§4.4.3), so a list of only those refuses
    /// every client that sends a certificate.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when `schemes` is empty or names a scheme
    /// twice, or when the `CertificateRequest`'s extensions would not fit
    /// in 65535 bytes with the [`certificate_authorities`](Self::certificate_authorities).
    pub fn with_signature_schemes(self, schemes: &'c [SignatureScheme]) -> Result<Self, Error> {
        if !super::config::nonempty_and_distinct(schemes)
            || !request_fits(schemes, self.authorities)
        {
            return Err(Error::InvalidConfig);
        }
        Ok(ClientCheck {
            signature_schemes: schemes,
            ..self
        })
    }

    /// The certificate authorities named in the `CertificateRequest`'s
    /// `certificate_authorities` (§4.2.4), to help the client pick a
    /// certificate: each the DER encoding of an X.501 `Name`, sent as
    /// given, unchecked. An empty list, the default, sends no extension.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when a name is empty, or when the
    /// `CertificateRequest`'s extensions would not fit in 65535 bytes.
    pub fn with_certificate_authorities(self, names: &'c [&'c [u8]]) -> Result<Self, Error> {
        if !request_fits(self.signature_schemes, names) {
            return Err(Error::InvalidConfig);
        }
        Ok(ClientCheck {
            authorities: names,
            ..self
        })
    }

    /// Refuses a client whose end-entity certificate has an RSA key of
    /// fewer than `bits` bits ([`Error::UnsupportedCertificate`]), as
    /// [`ClientConfig::with_min_rsa_bits`](crate::client::ClientConfig::with_min_rsa_bits)
    /// does for the server's: a floor below 1024 is taken as 1024, and
    /// the certificates above the end entity are the verifier's to judge.
    #[must_use]
    // not a const fn: `V` may have a destructor, which a const fn cannot
    // run on the `self` it consumes
    pub fn with_min_rsa_bits(self, bits: u16) -> Self {
        let min_rsa_bits = if bits < DEFAULT_MIN_RSA_BITS {
            DEFAULT_MIN_RSA_BITS
        } else {
            bits
        };
        ClientCheck {
            min_rsa_bits,
            ..self
        }
    }

    /// The verifier.
    #[must_use]
    pub const fn verifier(&self) -> &V {
        &self.verifier
    }

    /// The time the chain is checked at.
    #[must_use]
    pub const fn now(&self) -> UnixTime {
        self.now
    }

    /// Whether a client that sends no certificate is refused.
    #[must_use]
    pub const fn is_required(&self) -> bool {
        self.required
    }

    /// The signature schemes requested, most preferred first.
    #[must_use]
    pub const fn signature_schemes(&self) -> &'c [SignatureScheme] {
        self.signature_schemes
    }

    /// The certificate authorities named in the `CertificateRequest`.
    #[must_use]
    pub const fn certificate_authorities(&self) -> &'c [&'c [u8]] {
        self.authorities
    }

    /// The smallest RSA key accepted in the client's end-entity
    /// certificate, in bits.
    #[must_use]
    pub const fn min_rsa_bits(&self) -> u16 {
        self.min_rsa_bits
    }
}

/// Whether no name is empty (§4.2.4) and the `CertificateRequest`'s
/// extensions fit their two-byte length (each name's then fits too).
fn request_fits(schemes: &[SignatureScheme], authorities: &[&[u8]]) -> bool {
    !authorities.iter().any(|name| name.is_empty())
        && super::messages::certificate_request_extensions_len(schemes, authorities) <= 0xffff
}

/// The server asks for no client certificate: what
/// [`Connection::new`](super::Connection::new) makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NoClientAuth;

/// What a server [`Connection`](super::Connection) does about client
/// certificates: [`NoClientAuth`], or a [`ClientCheck`] to authenticate
/// the client with.
///
/// The trait is sealed; it cannot be implemented outside this crate. The
/// connection keeps what client authentication needs only for a
/// [`ClientCheck`], so a connection that asks for no certificate pays no
/// space for it.
pub trait ClientAuth: sealed::Sealed {}

impl ClientAuth for NoClientAuth {}

impl<V: ClientCertVerifier> ClientAuth for ClientCheck<'_, V> {}
