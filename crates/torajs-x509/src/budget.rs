//! Limits on the work of one path validation.

use crate::Error;

/// Limits on the work one call of
/// [`Verifier::verify_server_cert`](crate::Verifier::verify_server_cert)
/// may do, so that a peer cannot make path building take unbounded time
/// with many look-alike intermediates or name constraints.
///
/// A path verifier copies the budget for each call and spends from the
/// copy; [`NameConstraints::check`](crate::NameConstraints::check) spends
/// from the budget it is given, so the getters then read what is left.
/// Running out of any limit ends path building with an error, even if a
/// valid path might have been found later.
///
/// ```
/// use torajs_x509::Budget;
///
/// assert_eq!(Budget::default(), Budget::new(100, 200_000, 250_000));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Budget {
    signatures: usize,
    build_chain_calls: usize,
    name_constraint_comparisons: usize,
}

impl Budget {
    /// A budget of `signatures` signature verifications,
    /// `build_chain_calls` path building steps (one per candidate path
    /// extended) and `name_constraint_comparisons` comparisons of a name
    /// with a name constraint.
    #[must_use]
    pub const fn new(
        signatures: usize,
        build_chain_calls: usize,
        name_constraint_comparisons: usize,
    ) -> Self {
        Budget {
            signatures,
            build_chain_calls,
            name_constraint_comparisons,
        }
    }

    /// The signature verifications left.
    #[must_use]
    pub const fn signatures(&self) -> usize {
        self.signatures
    }

    /// The path building steps left.
    #[must_use]
    pub const fn build_chain_calls(&self) -> usize {
        self.build_chain_calls
    }

    /// The name constraint comparisons left.
    #[must_use]
    pub const fn name_constraint_comparisons(&self) -> usize {
        self.name_constraint_comparisons
    }

    pub(crate) fn spend_signature(&mut self) -> Result<(), Error> {
        spend(&mut self.signatures, Error::MaximumSignatureChecksExceeded)
    }

    pub(crate) fn spend_build_chain_call(&mut self) -> Result<(), Error> {
        spend(
            &mut self.build_chain_calls,
            Error::MaximumPathBuildCallsExceeded,
        )
    }

    pub(crate) fn spend_name_constraint_comparison(&mut self) -> Result<(), Error> {
        spend(
            &mut self.name_constraint_comparisons,
            Error::MaximumNameConstraintComparisonsExceeded,
        )
    }
}

impl Default for Budget {
    /// 100 signatures (the limit Go adopted for CVE-2018-16875), 200 000
    /// path building steps (as in mozilla::pkix) and 250 000 name
    /// constraint comparisons, the limits rustls/webpki uses.
    fn default() -> Self {
        Budget::new(100, 200_000, 250_000)
    }
}

fn spend(left: &mut usize, error: Error) -> Result<(), Error> {
    *left = left.checked_sub(1).ok_or(error)?;
    Ok(())
}
