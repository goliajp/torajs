//! IP address, directory name and structural rules of name constraints
//! (RFC 5280 §4.2.1.10), and the comparison budget.

mod names;

use names::{
    BUDGET, EMPTY_SUBJECT, OK, Outcome, VIOLATION, cert, check, directory, dns, ip, nc, san,
    subtrees, tlv,
};
use torajs_x509::{Budget, Cert, Error, NameConstraints};

#[test]
fn ip_constraints() {
    let v4_24 = ip(&[192, 0, 2, 0, 255, 255, 255, 0]);
    let v6_32 = {
        let mut b = vec![0x20, 0x01, 0x0d, 0xb8];
        b.extend([0; 12]);
        b.extend([0xff; 4]);
        b.extend([0; 12]);
        ip(&b)
    };
    let mapped = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 192, 0, 2, 7];
    let mut in_v6 = vec![0x20, 0x01, 0x0d, 0xb8];
    in_v6.extend([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    let cases: &[(Vec<u8>, Vec<u8>, Outcome)] = &[
        (
            nc(std::slice::from_ref(&v4_24), &[]),
            ip(&[192, 0, 2, 7]),
            OK,
        ),
        (
            nc(std::slice::from_ref(&v4_24), &[]),
            ip(&[192, 0, 3, 7]),
            VIOLATION,
        ),
        // the other family is outside the range, mapped or not
        (
            nc(std::slice::from_ref(&v4_24), &[]),
            ip(&mapped),
            VIOLATION,
        ),
        (nc(std::slice::from_ref(&v4_24), &[]), ip(&in_v6), VIOLATION),
        (nc(&[v4_24.clone(), v6_32.clone()], &[]), ip(&in_v6), OK),
        (
            nc(&[], std::slice::from_ref(&v4_24)),
            ip(&[192, 0, 2, 255]),
            VIOLATION,
        ),
        (
            nc(&[], std::slice::from_ref(&v4_24)),
            ip(&[192, 0, 1, 255]),
            OK,
        ),
        (nc(&[], std::slice::from_ref(&v4_24)), ip(&mapped), OK),
        (nc(&[], std::slice::from_ref(&v6_32)), ip(&in_v6), VIOLATION),
        // /0 covers every address of its family
        (nc(&[ip(&[0; 8])], &[]), ip(&[203, 0, 113, 9]), OK),
        // a /32 is one address
        (
            nc(&[ip(&[10, 0, 0, 1, 255, 255, 255, 255])], &[]),
            ip(&[10, 0, 0, 1]),
            OK,
        ),
        (
            nc(&[ip(&[10, 0, 0, 1, 255, 255, 255, 255])], &[]),
            ip(&[10, 0, 0, 2]),
            VIOLATION,
        ),
        // a /23: the base's host bits do not matter
        (
            nc(&[ip(&[10, 0, 1, 0, 255, 255, 254, 0])], &[]),
            ip(&[10, 0, 0, 9]),
            OK,
        ),
        (
            nc(&[ip(&[10, 0, 1, 0, 255, 255, 254, 0])], &[]),
            ip(&[10, 0, 2, 9]),
            VIOLATION,
        ),
    ];
    for (i, (constraints, entry, want)) in cases.iter().enumerate() {
        assert_eq!(&check(constraints, entry.clone()), want, "case {i}");
    }
}

#[test]
fn ip_masks_must_be_prefixes() {
    let malformed = Err(Error::MalformedNameConstraint);
    let from = |base: &[u8]| NameConstraints::from_der(&nc(&[ip(base)], &[])).map(|_| ());
    assert_eq!(from(&[10, 0, 0, 0, 255, 0, 255, 0]), malformed);
    assert_eq!(from(&[10, 0, 0, 0, 0b1011_0000, 0, 0, 0]), malformed);
    assert_eq!(from(&[10, 0, 0, 0, 0, 255, 255, 255]), malformed);
    assert_eq!(from(&[10, 0, 0, 0, 255, 255, 0b1111_1110, 1]), malformed);
    assert_eq!(from(&[10, 0, 0, 0, 255, 255, 0b1111_1110, 0]), OK);
    assert_eq!(from(&[10, 0, 0, 0, 0b1000_0000, 0, 0, 0]), OK);
    // only 8 or 32 bytes
    assert_eq!(from(&[10, 0, 0, 0]), malformed);
    assert_eq!(from(&[10, 0, 0, 0, 255, 255, 255]), malformed);
    assert_eq!(from(&[0; 16]), malformed);
    let mut v6 = vec![0u8; 16];
    v6.extend([0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(from(&v6), OK);
    v6[31] = 1;
    assert_eq!(from(&v6), malformed);
}

#[test]
fn directory_names_fail_closed() {
    let leaf_subject = None;
    let run = |c: &[u8], subject: Option<&[u8]>, entries: &[Vec<u8>]| {
        let nc = NameConstraints::from_der(c)?;
        let der = cert(
            subject,
            (!entries.is_empty()).then(|| san(entries)).as_deref(),
        );
        let mut budget = BUDGET;
        nc.check(&Cert::parse(&der).unwrap(), &mut budget)
    };
    let permitted = nc(&[directory()], &[]);
    let excluded = nc(&[], &[directory()]);
    // the leaf's own subject is a directoryName and cannot be compared
    assert_eq!(run(&permitted, leaf_subject, &[]), VIOLATION);
    assert_eq!(run(&excluded, leaf_subject, &[]), VIOLATION);
    // an empty subject is no name
    assert_eq!(
        run(&permitted, Some(EMPTY_SUBJECT), &[dns("example.com")]),
        OK
    );
    // a directoryName in the subject alternative name fails the same way
    assert_eq!(
        run(&excluded, Some(EMPTY_SUBJECT), &[directory()]),
        VIOLATION
    );
    // DNS constraints leave the subject alone
    assert_eq!(run(&nc(&[dns("example.com")], &[]), leaf_subject, &[]), OK);
}

#[test]
fn structure() {
    let malformed = Err(Error::MalformedNameConstraint);
    let from = |der: &[u8]| NameConstraints::from_der(der).map(|_| ());
    // neither list, or an empty list
    assert_eq!(from(&[0x30, 0x00]), malformed);
    assert_eq!(from(&[0x30, 0x02, 0xa0, 0x00]), malformed);
    assert_eq!(
        from(&tlv(
            0x30,
            &[subtrees(0xa0, &[dns("a.example")]), vec![0xa1, 0x00]].concat()
        )),
        malformed
    );
    // minimum or maximum present, even minimum 0
    let base = dns("example.com");
    let with = |extra: &[u8]| tlv(0x30, &tlv(0xa0, &tlv(0x30, &[&base[..], extra].concat())));
    assert_eq!(from(&with(&[0x80, 0x01, 0x00])), malformed);
    assert_eq!(from(&with(&[0x81, 0x01, 0x02])), malformed);
    // dNSName bases that are not DNS names or leading-dot names
    for bad in [
        "*.example.com",
        "example.com.",
        ".",
        "..example.com",
        "a..b",
        "exa mple.com",
        "-a.example",
    ] {
        assert_eq!(from(&nc(&[dns(bad)], &[])), malformed, "{bad:?}");
        assert_eq!(from(&nc(&[], &[dns(bad)])), malformed, "{bad:?}");
    }
    for good in ["", "example.com", ".example.com", "com", "Example.COM"] {
        assert_eq!(from(&nc(&[dns(good)], &[])), OK, "{good:?}");
    }
    // context-specific identifiers outside the nine GeneralName forms
    for id in [0xa2, 0x84, 0x89] {
        let base = tlv(id, b"example.com");
        assert_eq!(
            from(&nc(std::slice::from_ref(&base), &[])),
            Err(Error::BadDer),
            "{id:#04x}"
        );
        assert_eq!(from(&nc(&[], &[base])), Err(Error::BadDer), "{id:#04x}");
    }
    // list order is fixed, and nothing may follow
    assert_eq!(
        from(&tlv(
            0x30,
            &[
                subtrees(0xa1, &[dns("a.example")]),
                subtrees(0xa0, &[dns("b.example")])
            ]
            .concat()
        )),
        Err(Error::TrailingData)
    );
    let mut trailing = nc(&[dns("example.com")], &[]);
    trailing.push(0);
    assert_eq!(from(&trailing), Err(Error::TrailingData));
    assert_eq!(from(&[]), Err(Error::BadDer));
}

#[test]
fn comparisons_are_budgeted() {
    let value = nc(
        &[dns("a.example"), dns("b.example"), dns("c.example")],
        &[dns("d.example")],
    );
    let c = NameConstraints::from_der(&value).unwrap();
    let der = cert(
        Some(EMPTY_SUBJECT),
        Some(&san(&[dns("c.example"), dns("x.c.example")])),
    );
    let leaf = Cert::parse(&der).unwrap();
    // each name: three permitted bases, then one excluded
    let mut budget = BUDGET;
    assert_eq!(c.check(&leaf, &mut budget), OK);
    let spent = BUDGET.name_constraint_comparisons() - budget.name_constraint_comparisons();
    assert_eq!(spent, 8);
    // the other limits are not touched
    assert_eq!((budget.signatures(), budget.build_chain_calls()), (0, 0));
    let mut budget = Budget::new(0, 0, 8);
    assert_eq!(c.check(&leaf, &mut budget), OK);
    assert_eq!(budget.name_constraint_comparisons(), 0);
    let mut budget = Budget::new(0, 0, 7);
    assert_eq!(
        c.check(&leaf, &mut budget),
        Err(Error::MaximumNameConstraintComparisonsExceeded)
    );
}
