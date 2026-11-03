//! The ways a [`Connection`] starts: from its `ClientHello`, or from a
//! server flight the caller reached itself.

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::{Sha256, Sha384};

use super::buffers::{RecvBuf, SendBuf};
use super::state::{Hello, Link, State};
use super::{Connection, handshake};
use crate::client::flight::name_to_verify;
use crate::client::{ClientHello, ServerCertVerifier, ServerCheck, ServerFlight};
use crate::error::Error;
use crate::key_schedule::sealed::ByHash;
use crate::key_schedule::{HashAlgorithm, Transcript};
use crate::record::{HEADER_LEN, MIN_BUFFER_LEN};

impl<'c, 'b, V: ServerCertVerifier> Connection<'c, 'b, V> {
    /// Starts a connection: writes `hello` as the first record into
    /// `send`. The server's chain will be checked as `check` says, for
    /// the name chosen as [`ServerFlight::new`] does; `cpu` selects the
    /// hardware or the portable code of the record protection.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when a buffer is shorter than
    /// [`MIN_BUFFER_LEN`]; [`Error::InvalidServerName`] as for
    /// [`ServerFlight::new`]; the errors of
    /// [`ClientHello::encode_record`].
    pub fn new(
        hello: ClientHello<'c>,
        check: ServerCheck<'c, V>,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        check_buffers(recv, send)?;
        let (verifier, server_name, now) = check.into_parts();
        let server_name = name_to_verify(hello.config(), server_name)?;
        let mut send = SendBuf::new(send);
        let len = hello.encode_record(send.room())?;
        let mut sha256 = Transcript::<Sha256>::new();
        let mut sha384 = Transcript::<Sha384>::new();
        let message = &send.room()[HEADER_LEN..len];
        sha256.update(message);
        sha384.update(message);
        send.commit(len);
        let compatibility = hello.config().middlebox_compatibility();
        Ok(Connection {
            recv: RecvBuf::new(recv),
            state: State::Hello(Hello {
                hello,
                sha256,
                sha384,
                verifier,
                server_name,
                now,
            }),
            link: Link::new(send, cpu, compatibility),
        })
    }

    /// Takes over a handshake whose `ClientHello`s and `ServerHello` the
    /// caller wrote and read itself, from a [`ServerFlight`] that has
    /// read no message yet, under either hash. The dummy
    /// `change_cipher_spec` goes out before the client's `Finished` when
    /// the compatibility mode is on.
    ///
    /// Two things are left to the caller, since the connection cannot
    /// check them: it sent no `change_cipher_spec` of its own when the
    /// compatibility mode is on (§D.4 allows one), and it hands over,
    /// through [`recv_buf`](Self::recv_buf), every byte received after
    /// the record that ended with the `ServerHello`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidCall`] when `flight` has read a message;
    /// [`Error::BufferTooSmall`] when a buffer is shorter than
    /// [`MIN_BUFFER_LEN`].
    ///
    /// ```
    /// use torajs_crypto::cpu::CpuFeatures;
    /// use torajs_crypto::rand::{EntropyError, EntropySource};
    /// use torajs_crypto::sha2::Sha256;
    /// use torajs_tls::client::{
    ///     ClientConfig, ClientHello, Connection, DnsName, RECOMMENDED_BUFFER_LEN, ServerCheck,
    ///     ServerFlight, ServerHelloMessage,
    /// };
    /// use torajs_tls::key_schedule::Transcript;
    /// use torajs_tls::torajs_x509::{UnixTime, Verifier};
    /// use torajs_tls::{Error, MIN_BUFFER_LEN};
    ///
    /// # struct Os;
    /// # impl EntropySource for Os {
    /// #     fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
    /// #         buf.fill(0x42);
    /// #         Ok(())
    /// #     }
    /// # }
    /// // the caller sent the ClientHello and read the ServerHello itself
    /// let config = ClientConfig::new()
    ///     .with_server_name(DnsName::new("example.com")?)
    ///     .with_middlebox_compatibility(false);
    /// let hello = ClientHello::new(config, &mut Os)?;
    /// let mut out = [0u8; 512];
    /// let len = hello.encode(&mut out)?;
    /// let mut transcript = Transcript::<Sha256>::new();
    /// transcript.update(&out[..len]);
    /// // a ServerHello for TLS_AES_128_GCM_SHA256 with an X25519 key share
    /// let mut message = vec![2, 0, 0, 0, 0x03, 0x03];
    /// message.extend_from_slice(&[0x5a; 32]); // random
    /// message.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
    /// let exts = [0, 0x2b, 0, 2, 0x03, 0x04, 0, 0x33, 0, 36, 0, 0x1d, 0, 32];
    /// message.extend_from_slice(&[0, (exts.len() + 32) as u8]);
    /// message.extend_from_slice(&exts);
    /// message.extend_from_slice(&[9; 32]); // the server's X25519 public key
    /// message[3] = (message.len() - 4) as u8;
    /// let ServerHelloMessage::ServerHello(server_hello) = ServerHelloMessage::parse(&message)? else {
    ///     return Err(Error::UnexpectedMessage);
    /// };
    /// transcript.update(&message);
    /// let check = ServerCheck::new(Verifier::new(&[]), UnixTime::from_secs(1_800_000_000));
    /// let flight = ServerFlight::new(&hello, &server_hello, transcript, check)?;
    ///
    /// // from here on the connection drives the handshake
    /// let (mut recv, mut send) = ([0u8; RECOMMENDED_BUFFER_LEN], [0u8; MIN_BUFFER_LEN]);
    /// let conn = Connection::from_flight(flight, CpuFeatures::compile_time(), &mut recv, &mut send)?;
    /// assert!(conn.is_handshaking());
    /// assert!(conn.send_buf().is_empty());
    /// # Ok::<(), Error>(())
    /// ```
    pub fn from_flight<H: HashAlgorithm>(
        flight: ServerFlight<'c, H, V>,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        let link = flight_link(&flight, cpu, recv.len(), send)?;
        let state = match H::by_hash(flight) {
            ByHash::Sha256(flight) => State::Flight256(flight),
            ByHash::Sha384(flight) => State::Flight384(flight),
        };
        Ok(Connection {
            recv: RecvBuf::new(recv),
            state,
            link,
        })
    }
}

fn check_buffers(recv: &[u8], send: &[u8]) -> Result<(), Error> {
    if recv.len() < MIN_BUFFER_LEN || send.len() < MIN_BUFFER_LEN {
        return Err(Error::BufferTooSmall);
    }
    Ok(())
}

/// The link of a connection that starts at the server's flight.
fn flight_link<'c, 'b, H: HashAlgorithm, V: ServerCertVerifier>(
    flight: &ServerFlight<'c, H, V>,
    cpu: CpuFeatures,
    recv_len: usize,
    send: &'b mut [u8],
) -> Result<Link<'c, 'b>, Error> {
    if !flight.is_unread() {
        return Err(Error::InvalidCall);
    }
    if recv_len < MIN_BUFFER_LEN || send.len() < MIN_BUFFER_LEN {
        return Err(Error::BufferTooSmall);
    }
    let compatibility = flight.config().middlebox_compatibility();
    let mut link = Link::new(SendBuf::new(send), cpu, compatibility);
    handshake::enter_flight(&mut link, flight);
    Ok(link)
}
