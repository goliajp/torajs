//! `iPAddress` name constraints (RFC 5280 §4.2.1.10): an address followed
//! by a mask of the same length, 8 bytes for IPv4 and 32 for IPv6.

// the mask must be a run of one bits followed only by zero bits, which
// is the only form a CIDR prefix takes
pub(super) fn is_valid_constraint(base: &[u8]) -> bool {
    if base.len() != 8 && base.len() != 32 {
        return false;
    }
    let mask = &base[base.len() / 2..];
    let mut ended = false;
    for &b in mask {
        if ended {
            if b != 0 {
                return false;
            }
        } else if b != 0xff {
            if b.leading_ones() + b.trailing_zeros() != 8 {
                return false;
            }
            ended = true;
        }
    }
    true
}

// an address of another family is never inside the range: an IPv4
// address is not compared with an IPv4-mapped IPv6 range
pub(super) fn matches_constraint(presented: &[u8], base: &[u8]) -> bool {
    if base.len() != presented.len() * 2 {
        return false;
    }
    let (addr, mask) = base.split_at(presented.len());
    presented
        .iter()
        .zip(addr)
        .zip(mask)
        .all(|((&p, &a), &m)| p & m == a & m)
}
