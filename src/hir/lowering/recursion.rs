//! Enums that contain themselves by value have no fixed size: one diagnostic per cycle, before any instance is made.
use super::generics::Monomorphizer;
use crate::ast::{self, Type};
use crate::span::DiagnosticCode;
use std::collections::{HashMap, HashSet};

/// Which type parameters each generic enum stores by value.
type Stored = HashMap<String, Vec<bool>>;

impl Monomorphizer {
    /// Reports each cycle of this file at its first declared enum, at the
    /// variant that leads back to it. A cycle of structs alone is not an enum's.
    pub(in crate::hir) fn check_enum_recursion(&mut self, program: &[ast::Stmt]) {
        let stored = stored_parameters(self, program);
        // Type name -> the names stored by value by each of its variants.
        let mut graph: HashMap<&str, Vec<(Option<&ast::GenericVariant>, Vec<String>)>> =
            HashMap::new();
        let mut enums = Vec::new();
        // Each struct, with what each of its fields holds by value.
        let mut structs = Vec::new();
        for stmt in program {
            let (name, params, variants) = match stmt {
                ast::Stmt::StructDecl {
                    name, fields, span, ..
                }
                | ast::Stmt::GenericStructDecl {
                    name, fields, span, ..
                } => {
                    let params: Vec<String> = match stmt {
                        ast::Stmt::GenericStructDecl { params, .. } => {
                            params.iter().map(|p| p.name.clone()).collect()
                        }
                        _ => Vec::new(),
                    };
                    let mut found = Vec::new();
                    let mut per_field = Vec::new();
                    for field in fields {
                        let mut held = Vec::new();
                        by_value(&field.ty, &params, &stored, &mut held);
                        found.extend(held.iter().cloned());
                        per_field.push((field.name.clone(), held));
                    }
                    graph.insert(name, vec![(None, found)]);
                    structs.push((name.as_str(), *span, per_field));
                    continue;
                }
                ast::Stmt::EnumDecl { name, variants, .. } => (name, Vec::new(), variants),
                ast::Stmt::GenericEnumDecl {
                    name,
                    type_params,
                    variants,
                    ..
                } => (
                    name,
                    type_params.iter().map(|p| p.name.clone()).collect(),
                    variants,
                ),
                _ => continue,
            };
            let members = variants.iter().map(|variant| {
                let mut found = Vec::new();
                for ty in &variant.payload {
                    by_value(ty, &params, &stored, &mut found);
                }
                (Some(variant), found)
            });
            graph.insert(name, members.collect());
            enums.push(name.as_str());
        }
        let reaches = |from: &str, to: &str| {
            let (mut pending, mut seen) = (vec![from], HashSet::new());
            while let Some(name) = pending.pop() {
                if name == to {
                    return true;
                }
                if !seen.insert(name) {
                    continue;
                }
                let members = graph.get(name).into_iter().flatten();
                pending.extend(members.flat_map(|m| m.1.iter().map(String::as_str)));
            }
            false
        };
        let mut reported: Vec<&str> = Vec::new();
        let mut cycles = Vec::new();
        for &name in &enums {
            // Two enums that reach each other are one cycle.
            if reported
                .iter()
                .any(|first| reaches(first, name) && reaches(name, first))
            {
                continue;
            }
            let back = graph[name].iter().find_map(|(variant, found)| {
                variant.filter(|_| found.iter().any(|next| reaches(next, name)))
            });
            if let Some(variant) = back {
                reported.push(name);
                cycles.push((name.to_string(), variant.name.clone(), variant.span));
            }
        }
        // A struct that reaches itself with no enum on the way: an enum on the
        // cycle is reported above, at the enum.
        let mut struct_cycles = Vec::new();
        for (name, span, fields) in &structs {
            let through_enum = enums
                .iter()
                .any(|enum_name| reaches(name, enum_name) && reaches(enum_name, name));
            let back = fields
                .iter()
                .find(|(_, held)| held.iter().any(|next| reaches(next, name)));
            if let (false, Some((field, _))) = (through_enum, back) {
                struct_cycles.push((name.to_string(), field.clone(), *span));
            }
        }
        for (enum_name, variant, span) in cycles {
            self.span = span;
            self.error(
                DiagnosticCode::LayoutError,
                "hir.enum_recursive",
                &[("enum_name", enum_name), ("variant", variant)],
            );
        }
        for (struct_name, field, span) in struct_cycles {
            self.span = span;
            self.error(
                DiagnosticCode::LayoutError,
                "semantic_gate.struct_recursive_field",
                &[("struct", struct_name), ("field", field)],
            );
        }
    }
}

/// Imported generic types are already known; this file's are not yet.
fn stored_parameters(known: &Monomorphizer, program: &[ast::Stmt]) -> Stored {
    // Name -> its type parameters and every type it declares a value of.
    let mut types: HashMap<&str, (Vec<String>, Vec<&Type>)> = HashMap::new();
    for (name, def) in &known.enums {
        let held = def.variants.iter().flat_map(|v| &v.payload).collect();
        types.insert(name, (def.type_params.clone(), held));
    }
    for (name, def) in &known.generic_structs {
        let held = def.fields.iter().map(|f| &f.ty).collect();
        types.insert(name, (def.type_params.clone(), held));
    }
    for stmt in program {
        let (name, params, held) = match stmt {
            ast::Stmt::GenericEnumDecl {
                name,
                type_params,
                variants,
                ..
            } => {
                let held = variants.iter().flat_map(|v| &v.payload).collect();
                (name, type_params, held)
            }
            ast::Stmt::GenericStructDecl {
                name,
                params,
                fields,
                ..
            } => (name, params, fields.iter().map(|f| &f.ty).collect()),
            _ => continue,
        };
        let params = params.iter().map(|p| p.name.clone()).collect();
        types.insert(name, (params, held));
    }
    let mut stored: Stored = types
        .iter()
        .map(|(name, (params, _))| (name.to_string(), vec![false; params.len()]))
        .collect();
    loop {
        let mut changed = false;
        for (name, (params, held)) in &types {
            let mut found = Vec::new();
            for ty in held {
                by_value(ty, &[], &stored, &mut found);
            }
            for (index, param) in params.iter().enumerate() {
                if !stored[*name][index] && found.contains(param) {
                    if let Some(flags) = stored.get_mut(*name) {
                        flags[index] = true;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            return stored;
        }
    }
}

/// The names `ty` holds by value, other than `params`.
fn by_value(ty: &Type, params: &[String], stored: &Stored, found: &mut Vec<String>) {
    match ty {
        Type::Named(name) if !params.contains(name) => found.push(name.clone()),
        Type::Array { element, .. }
        | Type::ArrayNamed { element, .. }
        | Type::ArrayParam { element, .. } => by_value(element, params, stored, found),
        Type::Option { some } => by_value(some, params, stored, found),
        Type::Result { ok, err } => {
            by_value(ok, params, stored, found);
            by_value(err, params, stored, found);
        }
        Type::Generic { name, args } => {
            found.push(name.clone());
            let flags = stored.get(name).into_iter().flatten();
            for (arg, _) in args.iter().zip(flags).filter(|(_, stored)| **stored) {
                by_value(arg, params, stored, found);
            }
        }
        _ => {}
    }
}
