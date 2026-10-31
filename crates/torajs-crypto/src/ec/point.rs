//! Points in homogeneous projective coordinates `(X : Y : Z)`, standing for
//! the affine point `(X / Z, Y / Z)`; the point at infinity is `(0 : 1 : 0)`.
//!
//! Addition and doubling are the complete formulas for `a = -3` of Renes,
//! Costello and Batina, "Complete addition formulas for prime order
//! elliptic curves" (2015), Algorithms 4, 5 (mixed) and 6. They hold for
//! every pair of inputs, the point at infinity and `P + P` and `P + (-P)`
//! included, so no operation looks at its operands to pick a formula.
#![forbid(unsafe_code)]

use core::marker::PhantomData;

use super::Curve;
use crate::ct::Choice;
use crate::ct::zeroize::zeroize;

/// A point of curve `C`; coordinates in Montgomery form.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Projective<C, const N: usize> {
    pub(crate) x: [u64; N],
    pub(crate) y: [u64; N],
    pub(crate) z: [u64; N],
    curve: PhantomData<C>,
}

impl<C: Curve<N>, const N: usize> Projective<C, N> {
    /// The point at infinity.
    pub(crate) const IDENTITY: Self = Projective {
        x: [0; N],
        y: C::FIELD.one,
        z: [0; N],
        curve: PhantomData,
    };

    /// The generator.
    pub(crate) const GENERATOR: Self = Self::from_affine(C::GX, C::GY);

    /// The point with affine coordinates `(x, y)`; the caller has checked
    /// that it is on the curve.
    pub(crate) const fn from_affine(x: [u64; N], y: [u64; N]) -> Self {
        Projective {
            x,
            y,
            z: C::FIELD.one,
            curve: PhantomData,
        }
    }

    /// `self + q`, Algorithm 4 (12 multiplications, 2 by `b`).
    pub(crate) fn add(&self, q: &Self) -> Self {
        let f = &C::FIELD;
        let b = &C::B;
        let (x1, y1, z1) = (&self.x, &self.y, &self.z);
        let (x2, y2, z2) = (&q.x, &q.y, &q.z);
        let t0 = f.mul(x1, x2);
        let t1 = f.mul(y1, y2);
        let t2 = f.mul(z1, z2);
        let t3 = f.mul(&f.add(x1, y1), &f.add(x2, y2));
        let t3 = f.sub(&t3, &f.add(&t0, &t1));
        let t4 = f.mul(&f.add(y1, z1), &f.add(y2, z2));
        let t4 = f.sub(&t4, &f.add(&t1, &t2));
        let x3 = f.mul(&f.add(x1, z1), &f.add(x2, z2));
        let y3 = f.sub(&x3, &f.add(&t0, &t2));
        let z3 = f.mul(b, &t2);
        let x3 = f.sub(&y3, &z3);
        let x3 = f.add(&x3, &f.add(&x3, &x3));
        let z3 = f.sub(&t1, &x3);
        let x3 = f.add(&t1, &x3);
        let y3 = f.mul(b, &y3);
        let t2 = f.add(&t2, &f.add(&t2, &t2));
        let y3 = f.sub(&f.sub(&y3, &t2), &t0);
        let y3 = f.add(&y3, &f.add(&y3, &y3));
        let t0 = f.sub(&f.add(&t0, &f.add(&t0, &t0)), &t2);
        let t1 = f.mul(&t4, &y3);
        let t2 = f.mul(&t0, &y3);
        let y3 = f.add(&f.mul(&x3, &z3), &t2);
        let x3 = f.sub(&f.mul(&t3, &x3), &t1);
        let z3 = f.add(&f.mul(&t4, &z3), &f.mul(&t3, &t0));
        Projective {
            x: x3,
            y: y3,
            z: z3,
            curve: PhantomData,
        }
    }

    /// `self + (x2, y2)` for an affine point (Montgomery form), Algorithm 5
    /// (11 multiplications, 2 by `b`): Algorithm 4 with `Z2 = 1`. Complete
    /// for every `self`; the affine operand cannot be the point at
    /// infinity, and a caller that may hold none selects `self` instead.
    pub(crate) fn add_affine(&self, x2: &[u64; N], y2: &[u64; N]) -> Self {
        let f = &C::FIELD;
        let b = &C::B;
        let (x1, y1, z1) = (&self.x, &self.y, &self.z);
        let t0 = f.mul(x1, x2);
        let t1 = f.mul(y1, y2);
        let t3 = f.mul(&f.add(x1, y1), &f.add(x2, y2));
        let t3 = f.sub(&t3, &f.add(&t0, &t1));
        let t4 = f.add(&f.mul(y2, z1), y1);
        let y3 = f.add(&f.mul(x2, z1), x1);
        let z3 = f.mul(b, z1);
        let x3 = f.sub(&y3, &z3);
        let x3 = f.add(&x3, &f.add(&x3, &x3));
        let z3 = f.sub(&t1, &x3);
        let x3 = f.add(&t1, &x3);
        let y3 = f.mul(b, &y3);
        let t2 = f.add(z1, &f.add(z1, z1));
        let y3 = f.sub(&f.sub(&y3, &t2), &t0);
        let y3 = f.add(&y3, &f.add(&y3, &y3));
        let t0 = f.sub(&f.add(&t0, &f.add(&t0, &t0)), &t2);
        let t1 = f.mul(&t4, &y3);
        let t2 = f.mul(&t0, &y3);
        let y3 = f.add(&f.mul(&x3, &z3), &t2);
        let x3 = f.sub(&f.mul(&t3, &x3), &t1);
        let z3 = f.add(&f.mul(&t4, &z3), &f.mul(&t3, &t0));
        Projective {
            x: x3,
            y: y3,
            z: z3,
            curve: PhantomData,
        }
    }

    /// `2 self`, Algorithm 6 (8 multiplications, 2 by `b`, 3 squarings).
    pub(crate) fn double(&self) -> Self {
        let f = &C::FIELD;
        let b = &C::B;
        let (x, y, z) = (&self.x, &self.y, &self.z);
        let t0 = f.sq(x);
        let t1 = f.sq(y);
        let t2 = f.sq(z);
        let t3 = f.mul(x, y);
        let t3 = f.add(&t3, &t3);
        let z3 = f.mul(x, z);
        let z3 = f.add(&z3, &z3);
        let y3 = f.sub(&f.mul(b, &t2), &z3);
        let y3 = f.add(&y3, &f.add(&y3, &y3));
        let x3 = f.sub(&t1, &y3);
        let y3 = f.mul(&x3, &f.add(&t1, &y3));
        let x3 = f.mul(&x3, &t3);
        let t2 = f.add(&t2, &f.add(&t2, &t2));
        let z3 = f.sub(&f.sub(&f.mul(b, &z3), &t2), &t0);
        let z3 = f.add(&z3, &f.add(&z3, &z3));
        let t0 = f.sub(&f.add(&t0, &f.add(&t0, &t0)), &t2);
        let y3 = f.add(&y3, &f.mul(&t0, &z3));
        let t0 = f.mul(y, z);
        let t0 = f.add(&t0, &t0);
        let x3 = f.sub(&x3, &f.mul(&t0, &z3));
        let z3 = f.mul(&t0, &t1);
        let z3 = f.add(&z3, &z3);
        let z3 = f.add(&z3, &z3);
        Projective {
            x: x3,
            y: y3,
            z: z3,
            curve: PhantomData,
        }
    }

    /// `-self` when `c` is true, `self` otherwise.
    pub(crate) fn neg(&self, c: Choice) -> Self {
        let f = &C::FIELD;
        let mut minus_y = f.sub(&[0; N], &self.y);
        let y = f.select(c, &minus_y, &self.y);
        zeroize(&mut minus_y);
        Projective { y, ..*self }
    }

    /// `a` when `c` is true, `b` otherwise; every coordinate is read.
    pub(crate) fn select(c: Choice, a: &Self, b: &Self) -> Self {
        let f = &C::FIELD;
        Projective {
            x: f.select(c, &a.x, &b.x),
            y: f.select(c, &a.y, &b.y),
            z: f.select(c, &a.z, &b.z),
            curve: PhantomData,
        }
    }

    /// The affine coordinates (Montgomery form), with one field inversion.
    /// The point at infinity (`Z = 0`) gives `(0, 0)`.
    pub(crate) fn to_affine(self) -> ([u64; N], [u64; N]) {
        let f = &C::FIELD;
        let zinv = f.pow_const(&self.z, &C::INV_EXP);
        (f.mul(&self.x, &zinv), f.mul(&self.y, &zinv))
    }

    /// True when the affine point `(x, y)` satisfies `y^2 = x^3 - 3x + b`.
    pub(crate) fn on_curve(x: &[u64; N], y: &[u64; N]) -> Choice {
        let f = &C::FIELD;
        f.ct_eq(&f.sq(y), &rhs::<C, N>(x))
    }
}

/// `x^3 - 3x + b`, the right-hand side of the curve equation.
pub(crate) fn rhs<C: Curve<N>, const N: usize>(x: &[u64; N]) -> [u64; N] {
    let f = &C::FIELD;
    let three = f.add(&f.one, &f.add(&f.one, &f.one));
    f.add(&f.mul(&f.sub(&f.sq(x), &three), x), &C::B)
}
