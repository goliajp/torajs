/// Which nullish members a `T | null` / `T | undefined` type admits
/// besides `T`: `null`, `undefined`, or both. At least one, so a
/// narrow that removes every member it has answers `None` rather
/// than an empty set. The annotation spells the three cases apart
/// (`__null(T)`, `__undef(T)`, `__nullish(T)`); `null | undefined`
/// with no other member is `__nullish(never)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Nullish {
    Null,
    Undefined,
    Both,
}

impl Nullish {
    /// The marker's opening text, parenthesis included.
    pub(crate) const fn marker(self) -> &'static str {
        match self {
            Nullish::Null => "__null(",
            Nullish::Undefined => "__undef(",
            Nullish::Both => "__nullish(",
        }
    }

    /// The members either side admits.
    pub(crate) fn join(self, other: Nullish) -> Nullish {
        if self == other { self } else { Nullish::Both }
    }

    /// The annotations of the members admitted.
    pub(crate) const fn members(self) -> &'static [&'static str] {
        match self {
            Nullish::Null => &["null"],
            Nullish::Undefined => &["undefined"],
            Nullish::Both => &["null", "undefined"],
        }
    }

    pub(crate) const fn has_null(self) -> bool {
        matches!(self, Nullish::Null | Nullish::Both)
    }

    pub(crate) const fn has_undefined(self) -> bool {
        matches!(self, Nullish::Undefined | Nullish::Both)
    }

    /// The set holding `null` when `null` holds and `undefined` when
    /// `undefined` holds, or None for neither.
    pub(crate) const fn from_members(null: bool, undefined: bool) -> Option<Nullish> {
        match (null, undefined) {
            (true, true) => Some(Nullish::Both),
            (true, false) => Some(Nullish::Null),
            (false, true) => Some(Nullish::Undefined),
            (false, false) => None,
        }
    }

    /// Does `self` admit every member `other` admits?
    pub(crate) const fn covers(self, other: Nullish) -> bool {
        (self.has_null() || !other.has_null()) && (self.has_undefined() || !other.has_undefined())
    }

    /// The members left once `gone` is taken away, None for none.
    pub(crate) const fn without(self, gone: Nullish) -> Option<Nullish> {
        Nullish::from_members(
            self.has_null() && !gone.has_null(),
            self.has_undefined() && !gone.has_undefined(),
        )
    }

    /// The members both sides admit, None for none.
    pub(crate) const fn meet(self, other: Nullish) -> Option<Nullish> {
        Nullish::from_members(
            self.has_null() && other.has_null(),
            self.has_undefined() && other.has_undefined(),
        )
    }

    /// The nullish types the set admits.
    pub(crate) fn types(self) -> &'static [super::Type] {
        match self {
            Nullish::Null => &[super::Type::Null],
            Nullish::Undefined => &[super::Type::Undefined],
            Nullish::Both => &[super::Type::Null, super::Type::Undefined],
        }
    }

    /// The set holding exactly the nullish type `t`, None when `t` is
    /// neither `Null` nor `Undefined`.
    pub(crate) fn of_type(t: &super::Type) -> Option<Nullish> {
        match t {
            super::Type::Null => Some(Nullish::Null),
            super::Type::Undefined => Some(Nullish::Undefined),
            _ => None,
        }
    }

    /// What a slot `inner` admitting `self` says of `from` by the
    /// nullish members alone: a nullish value fits when the slot admits
    /// that member, a nullable one not when it carries a member the slot
    /// does not admit, and does when it is `inner` made nullable too.
    /// None leaves it to the inner types.
    pub(crate) fn fits(self, inner: &super::Type, from: &super::Type) -> Option<bool> {
        match from {
            super::Type::Nullable(_, carried) if !self.covers(*carried) => Some(false),
            super::Type::Nullable(f, _) if **f == *inner => Some(true),
            t => Nullish::of_type(t).map(|n| self.covers(n)),
        }
    }

    /// The nullish members a value of type `t` may hold, None for none.
    pub(crate) fn held_by(t: &super::Type) -> Option<Nullish> {
        match t {
            super::Type::Nullable(_, held) => Some(*held),
            t => Nullish::of_type(t),
        }
    }

    /// `t` admitting these members as well, as a union.
    pub(crate) fn union_with(self, t: super::Type) -> super::Type {
        super::Type::union_of(std::iter::once(t).chain(self.types().iter().cloned()))
    }
}

impl super::Type {
    /// `t` admitting the nullish members `n`.
    pub(crate) fn nullable(t: super::Type, n: Nullish) -> super::Type {
        super::Type::Nullable(Box::new(t), n)
    }

    /// `t | undefined`.
    pub(crate) fn or_undefined(t: super::Type) -> super::Type {
        super::Type::nullable(t, Nullish::Undefined)
    }

    /// `t | null`.
    pub(crate) fn or_null(t: super::Type) -> super::Type {
        super::Type::nullable(t, Nullish::Null)
    }

    /// `self` and `other` as one type when they differ at most in the
    /// nullish members they admit: the type admitting either side's.
    pub(crate) fn join_members(&self, other: &super::Type) -> Option<super::Type> {
        match (self, other) {
            _ if self == other => Some(self.clone()),
            (super::Type::Nullable(a, x), super::Type::Nullable(b, y)) if a == b => {
                Some(super::Type::Nullable(a.clone(), x.join(*y)))
            }
            _ => None,
        }
    }

    /// Does a slot of this type take every value of `t` as it is: `t`
    /// itself, or `t`'s type admitting every nullish member `t` admits?
    /// The members do not change the slot a value rides in.
    pub(crate) fn takes_members_of(&self, t: &super::Type) -> bool {
        match (self, t) {
            (super::Type::Nullable(a, wide), super::Type::Nullable(b, narrow)) => {
                a == b && wide.covers(*narrow)
            }
            _ => self == t,
        }
    }

    /// The type without the nullish members it admits.
    pub(crate) fn non_nullish(&self) -> &super::Type {
        match self {
            super::Type::Nullable(inner, _) => inner,
            t => t,
        }
    }

    /// Is this a nullable type admitting every nullish member
    /// `declared` admits? False when a narrow has ruled one out.
    pub(crate) fn holds_every_member(&self, declared: &super::Type) -> bool {
        match (self, Nullish::held_by(declared)) {
            (super::Type::Nullable(_, live), Some(d)) => live.covers(d),
            _ => false,
        }
    }
}
