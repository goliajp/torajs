//! The ways a [`Connection`] starts: from its `ClientHello`, or from a
//! server flight the caller reached itself.

use torajs_crypto::cpu::CpuFeatures;
use torajs_crypto::sha2::{Sha256, Sha384};
use torajs_x509::{ServerName, UnixTime};

use super::buffers::{RecvBuf, SendBuf};
use super::state::{Hello, Link, State};
use super::{Connection, handshake};
use crate::client::flight::name_to_verify;
use crate::client::{ClientHello, ServerCertVerifier, ServerFlight};
use crate::error::Error;
use crate::key_schedule::{HashAlgorithm, Transcript};
use crate::record::{HEADER_LEN, MIN_BUFFER_LEN};

impl<'c, 'b, V: ServerCertVerifier> Connection<'c, 'b, V> {
    /// Starts a connection: writes `hello` as the first record into
    /// `send`. The server's chain will be checked by `verifier` at `now`
    /// for the name chosen as [`ServerFlight::new`] does from
    /// `server_name`; `cpu` selects the hardware or the portable code of
    /// the record protection.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] when a buffer is shorter than
    /// [`MIN_BUFFER_LEN`]; [`Error::InvalidServerName`] as for
    /// [`ServerFlight::new`]; the errors of
    /// [`ClientHello::encode_record`].
    pub fn new(
        hello: ClientHello<'c>,
        verifier: V,
        server_name: Option<ServerName<'c>>,
        now: UnixTime,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        check_buffers(recv, send)?;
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
    /// caller wrote and read itself, from a [`ServerFlight`] under
    /// SHA-256 that has read no message yet. The dummy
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
    pub fn from_sha256_flight(
        flight: ServerFlight<'c, Sha256, V>,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        let link = flight_link(&flight, cpu, recv.len(), send)?;
        Ok(Connection {
            recv: RecvBuf::new(recv),
            state: State::Flight256(flight),
            link,
        })
    }

    /// As [`from_sha256_flight`](Self::from_sha256_flight), under
    /// SHA-384.
    ///
    /// # Errors
    ///
    /// As [`from_sha256_flight`](Self::from_sha256_flight).
    pub fn from_sha384_flight(
        flight: ServerFlight<'c, Sha384, V>,
        cpu: CpuFeatures,
        recv: &'b mut [u8],
        send: &'b mut [u8],
    ) -> Result<Self, Error> {
        let link = flight_link(&flight, cpu, recv.len(), send)?;
        Ok(Connection {
            recv: RecvBuf::new(recv),
            state: State::Flight384(flight),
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
