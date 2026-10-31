use super::inv::{field_inv, order_inv};
use super::params::P384;
use crate::ec::Curve;
use crate::testutil::check_inv_chain;

#[test]
fn field_chain_matches_fermat() {
    let f = &<P384 as Curve<6>>::FIELD;
    check_inv_chain(f, |a| field_inv(f, a), 200);
}

#[test]
fn order_chain_matches_fermat() {
    let o = &<P384 as Curve<6>>::ORDER;
    check_inv_chain(o, |a| order_inv(o, a), 200);
}
