//! The field entries of an OBJ node.

use super::{Builder, MEMBER, anns, opt_node};
use crate::ssa::Type;

impl Builder<'_, '_> {
    /// The field entries of an OBJ node: each field's name, its offset
    /// in the copy, and its node.
    pub(super) fn fields(
        &mut self,
        layout: &[(crate::ast::PropKey, Type)],
        anns: Option<anns::FieldAnns>,
    ) -> Option<()> {
        let (anns, optional) = anns.unzip();
        self.bytes.extend((layout.len() as u16).to_le_bytes());
        for (i, (key, fty)) in layout.iter().enumerate() {
            let start = self.bytes.len();
            self.bytes.extend([0; 4]);
            let off = crate::ssa_lower::OBJ_HEADER_SIZE as u32 + (i as u32) * 8;
            self.bytes.extend(off.to_le_bytes());
            let name = key.as_wtf8().as_bytes();
            self.bytes.extend((name.len() as u16).to_le_bytes());
            self.bytes.extend(name);
            let fann = anns.as_ref().and_then(|m| m.get(name).cloned());
            // an optional member's node: a value lacking the key leaves
            // it out of the copy
            if optional.as_ref().is_some_and(|o| o.contains(name))
                && opt_node(*fty, fann.as_deref())
            {
                self.bytes.push(MEMBER);
                self.members = true;
            }
            self.node(*fty, fann.as_deref())?;
            let end = self.bytes.len() as u32;
            self.bytes[start..start + 4].copy_from_slice(&end.to_le_bytes());
        }
        Some(())
    }
}
