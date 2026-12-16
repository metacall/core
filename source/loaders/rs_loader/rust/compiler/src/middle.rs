use super::rustc_ast;
use super::rustc_hir::def_id::DefId;
use super::rustc_middle::ty::{
    print::with_no_trimmed_paths, tls, AdtDef, AssocKind, Const, FloatTy, GenericArgKind,
    GenericArgsRef, GenericParamDefKind, IntTy, PolyFnSig, Ty, TyCtxt, TyKind, UintTy,
};
use super::{
    ConstValue, Function, FunctionParameter, FunctionType, Generic, Mutability, Reference,
};

pub fn handle_ty(ty: &Ty) -> FunctionParameter {
    let mut result = FunctionParameter {
        name: String::new(),
        mutability: Mutability::No,
        reference: Reference::No,
        ty: FunctionType::Null,
        type_args: vec![],
        // The paths are not trimmed, trimming them is only allowed when emitting diagnostics
        rust_type: with_no_trimmed_paths!(ty.to_string()),
    };
    match &ty.kind() {
        TyKind::Int(i) => match i {
            IntTy::I8 => result.ty = FunctionType::i8,
            IntTy::I16 => result.ty = FunctionType::i16,
            IntTy::I32 => result.ty = FunctionType::i32,
            IntTy::I64 => result.ty = FunctionType::i64,
            IntTy::I128 => result.ty = FunctionType::i128,
            IntTy::Isize => result.ty = FunctionType::isize,
        },
        TyKind::Uint(u) => match u {
            UintTy::U8 => result.ty = FunctionType::u8,
            UintTy::U16 => result.ty = FunctionType::u16,
            UintTy::U32 => result.ty = FunctionType::u32,
            UintTy::U64 => result.ty = FunctionType::u64,
            UintTy::U128 => result.ty = FunctionType::u128,
            UintTy::Usize => result.ty = FunctionType::usize,
        },
        TyKind::Float(f) => match f {
            FloatTy::F32 => result.ty = FunctionType::f32,
            FloatTy::F64 => result.ty = FunctionType::f64,
            _ => result.ty = FunctionType::Null,
        },
        TyKind::Bool => result.ty = FunctionType::bool,
        TyKind::Char => result.ty = FunctionType::char,
        // The registered type of str is std::string::String
        TyKind::Str => result.ty = FunctionType::String,
        TyKind::Ref(_, inner_ty, mutability) => {
            let mut inner = handle_ty(inner_ty);
            inner.reference = Reference::Yes;
            inner.mutability = match mutability {
                rustc_ast::Mutability::Mut => Mutability::Yes,
                rustc_ast::Mutability::Not => Mutability::No,
            };
            result = inner;
        }
        TyKind::RawPtr(inner_ty, _) => {
            result.ty = FunctionType::Ptr;
            result.type_args.push(handle_ty(inner_ty));
        }
        TyKind::Param(param) => {
            result.ty = FunctionType::Generic(param.name.to_string());
        }
        TyKind::Adt(def, gen) => {
            let def_ident = format!("{:?}", def);
            match def_ident.as_str() {
                "std::vec::Vec" => {
                    result.ty = FunctionType::Array;
                    let gen_arg = gen[0];
                    if let GenericArgKind::Type(ty) = gen_arg.kind() {
                        result.type_args.push(handle_ty(&ty));
                    } else {
                        eprintln!("Rust Loader: Expect generic arg, get nothing");
                    }
                }
                "std::collections::HashMap" => {
                    result.ty = FunctionType::Map;
                    let key = gen[0];
                    if let GenericArgKind::Type(ty) = key.kind() {
                        result.type_args.push(handle_ty(&ty));
                    } else {
                        eprintln!("Rust Loader: Expect key, get nothing");
                    }
                    let value = gen[1];
                    if let GenericArgKind::Type(ty) = value.kind() {
                        result.type_args.push(handle_ty(&ty));
                    } else {
                        eprintln!("Rust Loader: Expect value, get nothing");
                    }
                }
                "std::option::Option" => {
                    result.ty = FunctionType::Option;
                    if let GenericArgKind::Type(ty) = gen[0].kind() {
                        result.type_args.push(handle_ty(&ty));
                    }
                }
                "std::string::String" => result.ty = FunctionType::String,
                // The structs outside of the standard library are classes (i.e: Inner or the
                // instantiation of a class template Inner<i64, i64>), their values are objects
                _ if def.is_struct() => match class_name(*def, gen) {
                    Some(name) => {
                        result.ty = FunctionType::Class(name.clone());
                        result.rust_type = name;
                    }
                    None => result.ty = FunctionType::Null,
                },
                _ => result.ty = FunctionType::Null,
            }
        }
        _ => {}
    }
    result
}

/// Name of the class of a struct (i.e: Inner or Inner<i64, i64>), it is relative to the crate of the
/// struct, so it is the same in the crate of a template and in the crates of its instantiations
/// (where the compiler prints it with the path of the dependency), it is None for the structs of
/// the standard library and for the constants which are not values
fn class_name<'tcx>(def: AdtDef<'tcx>, args: GenericArgsRef<'tcx>) -> Option<String> {
    let name = tls::with(|tcx| match tcx.crate_name(def.did().krate).as_str() {
        "std" | "core" | "alloc" => None,
        _ => Some(tcx.item_name(def.did()).to_string()),
    })?;

    let mut types = Vec::new();

    for arg in args.iter() {
        match arg.kind() {
            GenericArgKind::Type(ty) => types.push(type_name(ty)),
            // The lifetimes are inferred where the class is used
            GenericArgKind::Lifetime(_) => {}
            GenericArgKind::Const(ct) => types.push(handle_const(ct)?.to_string()),
        }
    }

    if types.is_empty() {
        Some(name)
    } else {
        Some(format!("{}<{}>", name, types.join(", ")))
    }
}

/// Type in Rust syntax, the classes are relative to their crate (see class_name)
fn type_name(ty: Ty<'_>) -> String {
    match ty.kind() {
        TyKind::Adt(def, args) if def.is_struct() => {
            class_name(*def, args).unwrap_or_else(|| with_no_trimmed_paths!(ty.to_string()))
        }
        _ => with_no_trimmed_paths!(ty.to_string()),
    }
}

/// Constant argument of an instantiation (i.e: the 4 of Buffer<4>), it is None if it is not a
/// value of a type supported by the constant parameters (integers, bool and char)
pub fn handle_const(ct: Const<'_>) -> Option<ConstValue> {
    let value = ct.try_to_value()?;
    let scalar = value.try_to_leaf()?;

    match value.ty.kind() {
        TyKind::Bool => scalar.try_to_bool().ok().map(ConstValue::Bool),
        TyKind::Char => Some(ConstValue::Char(scalar.to_u32())),
        TyKind::Int(_) => Some(ConstValue::Int(scalar.to_int(scalar.size()))),
        TyKind::Uint(_) => i128::try_from(scalar.to_uint(scalar.size()))
            .ok()
            .map(ConstValue::Int),
        _ => None,
    }
}

/// Function (or method) from its definition in the type checked crate
pub fn handle_fn(tcx: TyCtxt<'_>, def_id: DefId) -> Function {
    let mut function = handle_signature(tcx, def_id, tcx.fn_sig(def_id).instantiate_identity());

    function.generics = handle_generics(tcx, def_id);

    function
}

/// Parameters of a template (generic function or struct), the types and the constants with their
/// type, the lifetimes are skipped as they are inferred by the compiler where the template is used
pub fn handle_generics(tcx: TyCtxt<'_>, def_id: DefId) -> Vec<Generic> {
    tcx.generics_of(def_id)
        .own_params
        .iter()
        .filter_map(|param| match param.kind {
            GenericParamDefKind::Lifetime => None,
            GenericParamDefKind::Type { .. } => Some(Generic::Type {
                name: param.name.to_string(),
            }),
            GenericParamDefKind::Const { .. } => Some(Generic::Const {
                name: param.name.to_string(),
                ty: handle_ty(&tcx.type_of(param.def_id).instantiate_identity()),
            }),
        })
        .collect()
}

/// Function from a signature of a definition, the signature can be the one of an instantiation
/// of a template (with the generics substituted), so the function has no generics
pub fn handle_signature<'tcx>(tcx: TyCtxt<'tcx>, def_id: DefId, sig: PolyFnSig<'tcx>) -> Function {
    let names = tcx.fn_arg_idents(def_id);
    let has_self = tcx
        .opt_associated_item(def_id)
        .is_some_and(|item| matches!(item.kind, AssocKind::Fn { has_self: true, .. }));

    let mut function = Function {
        name: tcx.item_name(def_id).to_string(),
        ret: None,
        args: vec![],
        generics: vec![],
    };

    for (idx, ty) in sig.inputs().skip_binder().iter().enumerate() {
        let mut param = handle_ty(ty);

        // The receiver of a method (self, &self or &mut self)
        if idx == 0 && has_self {
            param.ty = FunctionType::This;
        }

        param.name = names
            .get(idx)
            .copied()
            .flatten()
            .map(|name| name.to_string())
            .unwrap_or_else(|| format!("arg{}", idx));

        function.args.push(param);
    }

    let output = sig.output().skip_binder();

    // The unit type is the default return
    function.ret = match output.kind() {
        TyKind::Tuple(types) if types.is_empty() => None,
        _ => Some(handle_ty(&output)),
    };

    function
}

// pub fn extract_fn_from_export(ctxt: &TyCtxt, export: &Export) -> Option<Function> {
//     let Export {
//         ident, res, vis, ..
//     } = export;
//     // skip non public items
//     if !matches!(vis, Visibility::Public) {
//         return None;
//     }
//     match res {
//         Res::Def(DefKind::AssocFn, def_id) => {
//             let fn_sig = ctxt.fn_sig(*def_id);
//             let names = ctxt.hir_name(*def_id);
//             Some(handle_fn(ident.to_string(), &fn_sig, names))
//         }
//         _ => None,
//     }
// }
