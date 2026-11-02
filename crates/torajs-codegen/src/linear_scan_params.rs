//! Where the sweep homes a parameter that arrives in a register: in
//! that register, or, when a call or the emitters would overwrite it
//! there, in the register the entry moves it to.

use crate::isa::Isa;
use crate::linear_scan_lanes::reserved_scratch;
use crate::linear_scan_sweep::Sweep;
use crate::liveness::Interval;
use crate::reg::Reg;

impl<I: Isa> Sweep<'_, I> {
    /// Home a parameter arriving in `arg_reg` (an `is_fp` lane) and
    /// record it as active. `read` are the argument registers of the
    /// params something reads, known only where a parameter can
    /// arrive in reserved scratch.
    pub(crate) fn home_param(
        &mut self,
        vid: u32,
        interval: Interval,
        (arg_reg, is_fp): (Reg, bool),
        crossing: bool,
        read: &[Reg],
    ) {
        // Read nowhere: it needs no home, and its arrival register
        // stays in the pool, so a reserved-scratch param may move there.
        if I::ARG_IN_RESERVED && !read.contains(&arg_reg) {
            self.by_value.insert(vid, arg_reg);
            return;
        }
        let in_reserved = I::ARG_IN_RESERVED && reserved_scratch::<I>(arg_reg);
        if !crossing && !in_reserved {
            // Stays in its arg register; a pool register must not
            // be handed out while the param is live.
            self.by_value.insert(vid, arg_reg);
            if self.claim(arg_reg) {
                self.activate(vid, interval, arg_reg);
            }
            return;
        }
        // Arrives in reserved scratch and crosses no call: a free
        // caller-saved register no read param arrives in, so the
        // entry move overwrites no param still to be moved or read.
        // Otherwise the arg register would be clobbered: relocate to a
        // callee-saved reg (or spill); entry moves come from final
        // `by_value` after the sweep so a later `spill_at_active`
        // eviction stays sound.
        let staged = if crossing {
            None
        } else {
            self.take_caller_avoiding(is_fp, read)
        };
        let dst = staged.unwrap_or_else(|| self.alloc_crossing(vid, interval, is_fp));
        self.by_value.insert(vid, dst);
        self.activate(vid, interval, dst);
    }

    /// The first free caller-saved register of the class outside
    /// `avoid`, taken out of its pool.
    fn take_caller_avoiding(&mut self, is_fp: bool, avoid: &[Reg]) -> Option<Reg> {
        if is_fp {
            let at = (self.free_caller_fpr.iter()).position(|f| !avoid.contains(&Reg::Fpr(*f)))?;
            self.free_caller_fpr.remove(at).map(Reg::Fpr)
        } else {
            let at = (self.free_caller_gpr.iter()).position(|g| !avoid.contains(&Reg::Gpr(*g)))?;
            self.free_caller_gpr.remove(at).map(Reg::Gpr)
        }
    }
}
