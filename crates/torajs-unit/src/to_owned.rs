//! [`UnitView::to_unit`]: the owned unit a view was written from.

use alloc::borrow::ToOwned;

use crate::model::*;
use crate::model_reloc::*;
use crate::rows::*;
use crate::rows_reloc::*;
use crate::view::UnitView;

impl<'a> UnitView<'a> {
    /// Copies every row out. `parse` accepts only the packed layout
    /// [`Unit::write`] produces, so writing the result gives back the
    /// bytes this view was parsed from.
    pub fn to_unit(&self) -> Unit {
        Unit {
            name: self.name().into(),
            isa: self.isa(),
            format: self.format(),
            target_facts: self.target_facts().to_vec(),
            source_hash: *self.source_hash(),
            tags: self.tags(),
            deps: self.rows::<DepRow>().map(|d| d.name.into()).collect(),
            init: self.init(),
            exports: self.rows::<ExportRow>().map(export).collect(),
            types: self
                .rows::<TypeRow>()
                .map(|t| t.annotation.into())
                .collect(),
            signatures: self.rows().map(|s| self.signature(s)).collect(),
            classes: self.rows().map(|c| self.class(c)).collect(),
            methods: self.rows::<MethodRow>().map(method).collect(),
            anon_layouts: self.rows::<AnonLayoutRow>().map(anon).collect(),
            data: self.rows::<DataRow>().map(data).collect(),
            data_relocs: self.rows::<DataRelocRow>().map(data_reloc).collect(),
            strings: self.rows::<StringRow>().map(string).collect(),
            fn_names: self.rows::<FnNameRow>().map(fn_name).collect(),
            functions: self.rows().map(|f| self.function(f)).collect(),
            scan_facts: self.rows::<ScanFactRow>().map(scan_fact).collect(),
        }
    }

    fn signature(&self, s: SignatureRow) -> Signature {
        Signature {
            func: s.func,
            params: self.rows_in(s.params).map(|p| p.ty).collect(),
            ret: s.ret,
            result_repr: s.result_repr,
            ssa_params: self.rows_in(s.ssa_params).map(|p| p.ty).collect(),
            ssa_ret: s.ssa_ret,
        }
    }

    fn class(&self, c: ClassRow<'a>) -> Class {
        Class {
            name: c.name.into(),
            parent: c.parent,
            tag: c.tag,
            ctor: c.ctor,
            drop: c.drop,
            fields: self.rows_in(c.fields).map(field).collect(),
            is_named: c.is_named,
            is_generic: c.is_generic,
            shown: c.shown,
        }
    }

    fn function(&self, f: FunctionRow<'a>) -> Function {
        Function {
            symbol: f.symbol.into(),
            code: f.code.to_vec(),
            frame: f.frame,
            loops: self.rows_in(f.loops).collect(),
            relocs: self.rows_in(f.relocs).map(reloc).collect(),
        }
    }
}

fn export(e: ExportRow<'_>) -> Export {
    Export {
        name: e.name.into(),
        target: e.target,
    }
}

fn field(f: FieldRow<'_>) -> Field {
    Field {
        name: f.name.into(),
        offset: f.offset,
        ty: f.ty,
        type_tag: f.type_tag,
    }
}

fn method(m: MethodRow<'_>) -> Method {
    Method {
        class: m.class,
        name: m.name.into(),
        func: m.func,
        kind: m.kind,
        is_static: m.is_static,
        adapter: m.adapter,
        twin: m.twin,
        flags: m.flags,
    }
}

fn anon(a: AnonLayoutRow<'_>) -> AnonLayout {
    AnonLayout {
        shape: a.shape.into(),
        tag: a.tag,
    }
}

fn data(d: DataRow<'_>) -> DataGlobal {
    DataGlobal {
        name: d.name.into(),
        size: d.size,
        align: d.align,
        init: d.init.to_vec(),
        ty: d.ty,
    }
}

fn string(s: StringRow<'_>) -> LitString {
    LitString {
        bytes: s.bytes.to_vec(),
        is_latin1: s.is_latin1,
        length: s.length,
    }
}

fn fn_name(f: FnNameRow<'_>) -> FnName {
    FnName {
        func: f.func,
        name: f.name.into(),
        arity: f.arity,
        source: f.source,
    }
}

fn target(t: RelocTargetRef<'_>) -> RelocTarget {
    match t {
        RelocTargetRef::Func(i) => RelocTarget::Func(i),
        RelocTargetRef::BoxedEntry(i) => RelocTarget::BoxedEntry(i),
        RelocTargetRef::StaticStr(i) => RelocTarget::StaticStr(i),
        RelocTargetRef::DynStr(i) => RelocTarget::DynStr(i),
        RelocTargetRef::Data(i) => RelocTarget::Data(i),
        RelocTargetRef::Runtime(n) => RelocTarget::Runtime(n.to_owned()),
        RelocTargetRef::Program(name) => RelocTarget::Program(name.map(ToOwned::to_owned)),
    }
}

fn reloc(r: RelocRow<'_>) -> Reloc {
    Reloc {
        offset: r.offset,
        kind: r.kind,
        target: target(r.target),
    }
}

fn data_reloc(r: DataRelocRow<'_>) -> DataReloc {
    DataReloc {
        data: r.data,
        offset: r.offset,
        kind: r.kind,
        target: target(r.target),
    }
}

fn scan_fact(s: ScanFactRow<'_>) -> ScanFact {
    ScanFact {
        name: s.name.into(),
        data: s.data.to_vec(),
    }
}
