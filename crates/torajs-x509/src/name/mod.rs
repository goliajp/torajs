//! Server names, host-name matching and name constraints.

mod constraints;
mod dns;
mod ip;

use core::fmt;
use core::net::IpAddr;

pub use constraints::NameConstraints;
pub use dns::DnsName;

use crate::der::{Reader, Tag};
use crate::{Cert, Error};

/// The name a client expects the server's certificate to carry.
///
/// ```
/// use torajs_x509::ServerName;
///
/// assert!(matches!(ServerName::try_from("example.com"), Ok(ServerName::DnsName(_))));
/// assert!(matches!(ServerName::try_from("192.0.2.1"), Ok(ServerName::IpAddress(_))));
/// assert!(matches!(ServerName::try_from("2001:db8::1"), Ok(ServerName::IpAddress(_))));
/// assert!(ServerName::try_from("not a name").is_err());
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ServerName<'a> {
    /// A DNS host name, matched against `dNSName` entries.
    DnsName(DnsName<'a>),
    /// An IPv4 or IPv6 address, matched against `iPAddress` entries.
    IpAddress(IpAddr),
}

impl<'a> TryFrom<&'a str> for ServerName<'a> {
    type Error = Error;

    /// Reads an IP address literal (dotted-quad IPv4, or IPv6 text without
    /// brackets), or else a DNS name as [`DnsName::try_from`] does.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidDnsName`] when `s` is neither.
    fn try_from(s: &'a str) -> Result<Self, Error> {
        match s.parse::<IpAddr>() {
            Ok(ip) => Ok(ServerName::IpAddress(ip)),
            Err(_) => DnsName::try_from(s).map(ServerName::DnsName),
        }
    }
}

impl<'a> From<DnsName<'a>> for ServerName<'a> {
    fn from(name: DnsName<'a>) -> Self {
        ServerName::DnsName(name)
    }
}

impl From<IpAddr> for ServerName<'_> {
    fn from(ip: IpAddr) -> Self {
        ServerName::IpAddress(ip)
    }
}

impl fmt::Display for ServerName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServerName::DnsName(name) => fmt::Display::fmt(name, f),
            ServerName::IpAddress(ip) => fmt::Display::fmt(ip, f),
        }
    }
}

impl Cert<'_> {
    /// Checks that the certificate names `name` in its subject alternative
    /// name extension (RFC 9525 §6).
    ///
    /// - A DNS name matches a `dNSName` entry, ignoring ASCII case and a
    ///   trailing dot on `name`. An entry may start with a wildcard label
    ///   `*`, which stands for exactly one label and must be followed by at
    ///   least two more (`*.example.com`); a `*` anywhere else, or as part
    ///   of a label, never matches. Internationalized names are compared
    ///   as A-labels (`xn--…`), which the caller provides.
    /// - An IP address matches an `iPAddress` entry of the same family byte
    ///   for byte. An IPv4 address does not match its IPv4-mapped IPv6 form
    ///   or the reverse.
    /// - Malformed `dNSName` entries and entries of other types are
    ///   skipped. The subject common name is never consulted (RFC 9525
    ///   §6.1), so a certificate without the extension matches nothing.
    /// - Entries are read in order and the first match returns `Ok`, so
    ///   nothing after it is read or checked.
    ///
    /// ```
    /// use torajs_x509::{Cert, Error, ServerName};
    ///
    /// fn check(der: &[u8], host: &str) -> Result<(), Error> {
    ///     Cert::parse(der)?.verify_is_valid_for_name(&ServerName::try_from(host)?)
    /// }
    ///
    /// assert_eq!(check(&[], "example.com"), Err(Error::BadDer));
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::CertNotValidForName`] when no entry matches;
    /// [`Error::BadDer`] for a malformed extension, an empty one, an entry
    /// whose identifier is not one of the nine `GeneralName` forms of RFC
    /// 5280 §4.2.1.6, or an `iPAddress` entry that is neither 4 nor 16
    /// bytes long, when read before a matching entry.
    pub fn verify_is_valid_for_name(&self, name: &ServerName<'_>) -> Result<(), Error> {
        let san = self.subject_alt_name().ok_or(Error::CertNotValidForName)?;
        for entry in general_names(san)? {
            let hit = match (entry?, name) {
                (GeneralName::Dns(presented), ServerName::DnsName(reference)) => {
                    dns::matches_reference(presented, reference.as_str().as_bytes())
                }
                (GeneralName::Ip(presented), ServerName::IpAddress(IpAddr::V4(ip))) => {
                    presented == ip.octets()
                }
                (GeneralName::Ip(presented), ServerName::IpAddress(IpAddr::V6(ip))) => {
                    presented == ip.octets()
                }
                _ => false,
            };
            if hit {
                return Ok(());
            }
        }
        Err(Error::CertNotValidForName)
    }
}

// a GeneralName (RFC 5280 §4.2.1.6) in the forms the crate interprets;
// every other form is kept as its identifier octet
#[derive(Clone, Copy, Debug)]
enum GeneralName<'a> {
    Dns(&'a [u8]),
    Ip(&'a [u8]),
    Directory,
    Other(u8),
}

const DNS_NAME: u8 = 0x82;
const DIRECTORY_NAME: u8 = 0xa4;
const IP_ADDRESS: u8 = 0x87;

fn read_general_name<'a>(r: &mut Reader<'a>) -> Result<GeneralName<'a>, Error> {
    let (tag, value, _) = r.read_tlv()?;
    match tag.as_u8() {
        DNS_NAME => Ok(GeneralName::Dns(value)),
        IP_ADDRESS => Ok(GeneralName::Ip(value)),
        // directoryName is an EXPLICIT tag around a Name, a SEQUENCE
        DIRECTORY_NAME => {
            Reader::read_all(value, |r| r.read(Tag::SEQUENCE)).map(|_| GeneralName::Directory)
        }
        // otherName, rfc822Name, x400Address, ediPartyName,
        // uniformResourceIdentifier and registeredID; any other identifier,
        // such as [2] constructed or [9], is no GeneralName at all
        id @ (0xa0 | 0x81 | 0xa3 | 0xa5 | 0x86 | 0x88) => Ok(GeneralName::Other(id)),
        _ => Err(Error::BadDer),
    }
}

// GeneralNames ::= SEQUENCE SIZE (1..MAX) OF GeneralName
fn general_names(der: &[u8]) -> Result<GeneralNames<'_>, Error> {
    let names = Reader::read_all(der, |r| r.read(Tag::SEQUENCE))?;
    if names.is_empty() {
        return Err(Error::BadDer);
    }
    Ok(GeneralNames(Reader::new(names)))
}

struct GeneralNames<'a>(Reader<'a>);

impl<'a> Iterator for GeneralNames<'a> {
    type Item = Result<GeneralName<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() {
            return None;
        }
        // a subject's address is 4 or 16 bytes; a constraint's is twice that
        let name = read_general_name(&mut self.0).and_then(|name| match name {
            GeneralName::Ip(ip) if ip.len() != 4 && ip.len() != 16 => Err(Error::BadDer),
            name => Ok(name),
        });
        if name.is_err() {
            self.0 = Reader::new(&[]);
        }
        Some(name)
    }
}
