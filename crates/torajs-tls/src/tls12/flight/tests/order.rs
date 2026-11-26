//! Messages out of the order of the server's flight, and a
//! ChangeCipherSpec before the client has answered, are refused.

use super::*;

#[test]
fn messages_out_of_order_and_an_early_change_cipher_spec_are_refused() {
    let mut run = start();
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    assert_eq!(run.feed(&message(14, &[])), Err(Error::UnexpectedMessage));
    run.feed(&Server::certificate()).unwrap();
    assert_eq!(run.feed(&message(14, &[])), Err(Error::UnexpectedMessage));
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    let ske = run.server.key_exchange(&run.client_random);
    run.feed(&ske).unwrap();
    assert_eq!(run.feed(&message(14, &[0])), Err(Error::DecodeError));
    run.feed(&message(13, &[1, 64, 0, 2, 4, 3, 0, 0])).unwrap();
    assert_eq!(
        run.feed(&message(13, &[1, 64, 0, 2, 4, 3, 0, 0])),
        Err(Error::UnexpectedMessage)
    );
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    assert_eq!(run.feed(&message(14, &[])), Ok(Progress12::Answer));
    assert_eq!(
        run.feed(&message(20, &[0; 12])),
        Err(Error::UnexpectedMessage)
    );
    assert_eq!(
        run.flight.answer(&mut [0u8; 60]).err(),
        Some(Error::BufferTooSmall)
    );
    let (_, fin) = run.answer(true);
    assert_eq!(run.feed(&fin), Err(Error::UnexpectedMessage));
    run.flight.change_cipher_spec().unwrap();
    assert_eq!(
        run.flight.change_cipher_spec().err(),
        Some(Error::UnexpectedMessage)
    );
    // only the Finished may follow the server's ChangeCipherSpec
    assert_eq!(
        run.flight.read(&[0, 0, 0, 0]),
        Err(Error::UnexpectedMessage)
    );
    assert_eq!(
        run.flight.read(&message(20, &[0; 11])),
        Err(Error::DecodeError)
    );
}
