//! `#[derive(Ooxml)]`: turns schema binding declarations into a codec and a binding table.
//!
//! On a struct: `#[ooxml(ct = "a:CT_Name")]`, and on each field one of
//! `#[ooxml(attr = "name")]`, `#[ooxml(child = "a:name")]`, `#[ooxml(child = "a:name", simple)]`,
//! `#[ooxml(choice)]` or `#[ooxml(unknown)]`. A field's type is `T`, `Option<T>` or `Vec<T>`.
//! On an enum: `#[ooxml(choice)]`, and on each single-field variant `#[ooxml(child = "a:name")]`
//! or `#[ooxml(child = "a:name", simple)]`.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Ts;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, LitStr, Type, parse_macro_input};

#[derive(Default)]
struct Spec {
    ct: Option<String>,
    attr: Option<String>,
    child: Option<String>,
    simple: bool,
    choice: bool,
    unknown: bool,
}

fn spec(attrs: &[syn::Attribute]) -> syn::Result<Spec> {
    let mut s = Spec::default();
    for a in attrs.iter().filter(|a| a.path().is_ident("ooxml")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("ct") {
                s.ct = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("attr") {
                s.attr = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("child") {
                s.child = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("simple") {
                s.simple = true;
            } else if m.path.is_ident("choice") {
                s.choice = true;
            } else if m.path.is_ident("unknown") {
                s.unknown = true;
            } else {
                return Err(m.error("unknown ooxml key"));
            }
            Ok(())
        })?;
    }
    Ok(s)
}

#[derive(Clone, Copy, PartialEq)]
enum Card {
    One,
    Opt,
    Many,
}

fn card(ty: &Type) -> (Card, Type) {
    if let Type::Path(p) = ty {
        if let Some(seg) = p.path.segments.last() {
            if let syn::PathArguments::AngleBracketed(args) = &seg.arguments {
                if let Some(syn::GenericArgument::Type(inner)) = args.args.first() {
                    if seg.ident == "Option" {
                        return (Card::Opt, inner.clone());
                    }
                    if seg.ident == "Vec" {
                        return (Card::Many, inner.clone());
                    }
                }
            }
        }
    }
    (Card::One, ty.clone())
}

/// `uri == runtime::uri_of(prefix) && local == name` for an `"a:name"` or `"name"` literal.
fn name_test(qname: &str, uri: Ts, local: Ts) -> Ts {
    match qname.split_once(':') {
        Some((p, l)) => quote! { (::ooxml_runtime::uri_of(#p) == Some(#uri) && #local == #l) },
        None => quote! { (#uri.is_empty() && #local == #qname) },
    }
}

#[proc_macro_derive(Ooxml, attributes(ooxml))]
pub fn derive(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let out = match &input.data {
        Data::Struct(s) => derive_struct(&input, s),
        Data::Enum(e) => derive_enum(&input, e),
        Data::Union(_) => Err(syn::Error::new_spanned(&input.ident, "unions are not supported")),
    };
    out.unwrap_or_else(|e| e.to_compile_error()).into()
}

fn derive_struct(input: &DeriveInput, data: &syn::DataStruct) -> syn::Result<Ts> {
    let name = &input.ident;
    let rust = name.to_string();
    let ct = spec(&input.attrs)?.ct.ok_or_else(|| syn::Error::new_spanned(name, "missing #[ooxml(ct = ...)]"))?;
    let Fields::Named(fields) = &data.fields else { return Err(syn::Error::new_spanned(name, "named fields required")) };

    let mut decls = Vec::new();
    let mut attr_arms = Vec::new();
    let mut child_arms = Vec::new();
    let mut finals = Vec::new();
    let mut writes_attr = Vec::new();
    let mut writes_child = Vec::new();
    let mut bindings = Vec::new();
    let mut unknown_field = None;

    for f in &fields.named {
        let id = f.ident.clone().ok_or_else(|| syn::Error::new_spanned(f, "named field"))?;
        let field_name = id.to_string();
        let tmp = format_ident!("__{}", id);
        let s = spec(&f.attrs)?;
        let (c, inner) = card(&f.ty);
        if s.unknown {
            unknown_field = Some(id.clone());
            continue;
        }
        if let Some(an) = &s.attr {
            let test = name_test(an, quote!(a.uri.as_str()), quote!(a.local.as_str()));
            decls.push(quote! { let mut #tmp: Option<#inner> = None; });
            attr_arms.push(quote! {
                if #test {
                    #tmp = Some(<#inner as ::ooxml_runtime::Value>::parse(&a.value)
                        .map_err(|e| ::ooxml_runtime::bad_value(#an, &a.value, &e))?);
                    continue;
                }
            });
            finals.push(match c {
                Card::One => quote! { let #id = #tmp.ok_or_else(|| ::ooxml_runtime::missing(concat!("@", #an), #ct))?; },
                _ => quote! { let #id = #tmp; },
            });
            writes_attr.push(match c {
                Card::One => quote! { w.attr(#an, &::ooxml_runtime::Value::format(&self.#id)); },
                _ => quote! { if let Some(v) = &self.#id { w.attr(#an, &::ooxml_runtime::Value::format(v)); } },
            });
            bindings.push(quote! { ::ooxml_runtime::FieldBinding { field: #field_name, kind: ::ooxml_runtime::FieldKind::Attribute, xml: #an, choice: None } });
        } else if let Some(cn) = &s.child {
            let test = name_test(cn, quote!(s.uri.as_str()), quote!(s.local.as_str()));
            let read_one = if s.simple {
                quote! { { let t = r.text(&s)?; <#inner as ::ooxml_runtime::Value>::parse(&t).map_err(|e| ::ooxml_runtime::bad_value(#cn, &t, &e))? } }
            } else {
                quote! { <#inner as ::ooxml_runtime::Element>::read(r, &s)? }
            };
            let write_one = |v: Ts| {
                if s.simple {
                    quote! { w.simple(#cn, &::ooxml_runtime::Value::format(#v)); }
                } else {
                    quote! { ::ooxml_runtime::Element::write(#v, w, #cn); }
                }
            };
            match c {
                Card::Many => {
                    decls.push(quote! { let mut #tmp: Vec<#inner> = Vec::new(); });
                    child_arms.push(quote! { if #test { #tmp.push(#read_one); known += 1; continue; } });
                    finals.push(quote! { let #id = #tmp; });
                    let wv = write_one(quote!(v));
                    writes_child.push(quote! { for v in &self.#id { flush(w, &mut pending, written); #wv written += 1; } });
                }
                _ => {
                    decls.push(quote! { let mut #tmp: Option<#inner> = None; });
                    child_arms.push(quote! { if #test && #tmp.is_none() { #tmp = Some(#read_one); known += 1; continue; } });
                    finals.push(match c {
                        Card::One => quote! { let #id = #tmp.ok_or_else(|| ::ooxml_runtime::missing(#cn, #ct))?; },
                        _ => quote! { let #id = #tmp; },
                    });
                    let wv = write_one(quote!(v));
                    writes_child.push(match c {
                        Card::One => quote! { { let v = &self.#id; flush(w, &mut pending, written); #wv written += 1; } },
                        _ => quote! { if let Some(v) = &self.#id { flush(w, &mut pending, written); #wv written += 1; } },
                    });
                }
            }
            bindings.push(quote! { ::ooxml_runtime::FieldBinding { field: #field_name, kind: ::ooxml_runtime::FieldKind::Child, xml: #cn, choice: None } });
        } else if s.choice {
            let test = quote! { <#inner as ::ooxml_runtime::Choice>::matches(&s.uri, &s.local) };
            let read_one = quote! { <#inner as ::ooxml_runtime::Choice>::read(r, &s)? };
            match c {
                Card::Many => {
                    decls.push(quote! { let mut #tmp: Vec<#inner> = Vec::new(); });
                    child_arms.push(quote! { if #test { #tmp.push(#read_one); known += 1; continue; } });
                    finals.push(quote! { let #id = #tmp; });
                    writes_child.push(quote! { for v in &self.#id { flush(w, &mut pending, written); ::ooxml_runtime::Choice::write(v, w); written += 1; } });
                }
                _ => {
                    decls.push(quote! { let mut #tmp: Option<#inner> = None; });
                    child_arms.push(quote! { if #test && #tmp.is_none() { #tmp = Some(#read_one); known += 1; continue; } });
                    finals.push(match c {
                        Card::One => quote! { let #id = #tmp.ok_or_else(|| ::ooxml_runtime::missing(#field_name, #ct))?; },
                        _ => quote! { let #id = #tmp; },
                    });
                    writes_child.push(match c {
                        Card::One => quote! { { flush(w, &mut pending, written); ::ooxml_runtime::Choice::write(&self.#id, w); written += 1; } },
                        _ => quote! { if let Some(v) = &self.#id { flush(w, &mut pending, written); ::ooxml_runtime::Choice::write(v, w); written += 1; } },
                    });
                }
            }
            bindings.push(quote! { ::ooxml_runtime::FieldBinding { field: #field_name, kind: ::ooxml_runtime::FieldKind::Choice, xml: "", choice: Some(<#inner as ::ooxml_runtime::BoundChoice>::binding) } });
        } else {
            return Err(syn::Error::new_spanned(f, "field needs an #[ooxml(...)] declaration"));
        }
    }
    let unknown = unknown_field.ok_or_else(|| syn::Error::new_spanned(name, "missing #[ooxml(unknown)] field"))?;
    let field_ids: Vec<_> = fields.named.iter().filter_map(|f| f.ident.clone()).filter(|i| *i != unknown).collect();

    Ok(quote! {
        impl ::ooxml_runtime::Element for #name {
            #[allow(unused_mut, unused_variables)]
            fn read(r: &mut ::ooxml_runtime::Reader<'_>, start: &::ooxml_runtime::Start) -> Result<Self, ::ooxml_runtime::ReadError> {
                #(#decls)*
                let mut unknown = ::ooxml_runtime::Unknown::default();
                for a in &start.attrs {
                    #(#attr_arms)*
                    unknown.attrs.push(a.clone());
                }
                let mut known = 0usize;
                if !start.empty {
                    loop {
                        match r.next()? {
                            ::ooxml_runtime::Item::End => break,
                            ::ooxml_runtime::Item::Text(t) => {
                                if !t.trim().is_empty() { return Err(::ooxml_runtime::unexpected_text(#ct, &t)); }
                            }
                            ::ooxml_runtime::Item::Start(s) => {
                                #(#child_arms)*
                                unknown.children.push((known, r.capture(&s)?));
                            }
                        }
                    }
                }
                #(#finals)*
                Ok(#name { #(#field_ids,)* #unknown: unknown })
            }

            #[allow(unused_mut, unused_variables, unused_assignments)]
            fn write(&self, w: &mut ::ooxml_runtime::Writer, name: &str) {
                w.open(name);
                #(#writes_attr)*
                for a in &self.#unknown.attrs { w.unknown_attr(a); }
                let mut pending: Vec<&(usize, ::ooxml_runtime::Opaque)> = self.#unknown.children.iter().collect();
                let mut body = ::ooxml_runtime::Writer { out: String::new(), root: false };
                {
                    let w = &mut body;
                    let mut written = 0usize;
                    fn flush(w: &mut ::ooxml_runtime::Writer, pending: &mut Vec<&(usize, ::ooxml_runtime::Opaque)>, written: usize) {
                        while let Some(first) = pending.first() {
                            if first.0 > written { break; }
                            w.opaque(&first.1);
                            pending.remove(0);
                        }
                    }
                    #(#writes_child)*
                    for (_, o) in pending.drain(..) { w.opaque(o); }
                }
                if body.out.is_empty() {
                    w.close_empty();
                } else {
                    w.close_start();
                    w.out.push_str(&body.out);
                    w.end(name);
                }
            }
        }

        impl ::ooxml_runtime::Bound for #name {
            fn binding() -> ::ooxml_runtime::TypeBinding {
                ::ooxml_runtime::TypeBinding { rust: #rust, ct: #ct, fields: &[#(#bindings),*] }
            }
        }
    })
}

fn derive_enum(input: &DeriveInput, data: &syn::DataEnum) -> syn::Result<Ts> {
    let name = &input.ident;
    let rust = name.to_string();
    let mut tests = Vec::new();
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let mut variants = Vec::new();
    for v in &data.variants {
        let s = spec(&v.attrs)?;
        let cn = s.child.ok_or_else(|| syn::Error::new_spanned(v, "variant needs #[ooxml(child = ...)]"))?;
        let Fields::Unnamed(u) = &v.fields else { return Err(syn::Error::new_spanned(v, "one unnamed field")) };
        let ty = &u.unnamed.first().ok_or_else(|| syn::Error::new_spanned(v, "one unnamed field"))?.ty;
        let vid = &v.ident;
        let test = name_test(&cn, quote!(uri), quote!(local));
        let test_s = name_test(&cn, quote!(s.uri.as_str()), quote!(s.local.as_str()));
        tests.push(test);
        if s.simple {
            reads.push(quote! { if #test_s { let t = r.text(s)?; return Ok(#name::#vid(<#ty as ::ooxml_runtime::Value>::parse(&t).map_err(|e| ::ooxml_runtime::bad_value(#cn, &t, &e))?)); } });
            writes.push(quote! { #name::#vid(v) => w.simple(#cn, &::ooxml_runtime::Value::format(v)), });
        } else {
            reads.push(quote! { if #test_s { return Ok(#name::#vid(<#ty as ::ooxml_runtime::Element>::read(r, s)?)); } });
            writes.push(quote! { #name::#vid(v) => ::ooxml_runtime::Element::write(v, w, #cn), });
        }
        let vname = vid.to_string();
        variants.push(quote! { (#vname, #cn) });
    }
    Ok(quote! {
        impl ::ooxml_runtime::Choice for #name {
            fn matches(uri: &str, local: &str) -> bool { #(#tests)||* }
            fn read(r: &mut ::ooxml_runtime::Reader<'_>, s: &::ooxml_runtime::Start) -> Result<Self, ::ooxml_runtime::ReadError> {
                #(#reads)*
                Err(::ooxml_runtime::ReadError(format!("<{}> is no variant of {}", s.local, #rust)))
            }
            fn write(&self, w: &mut ::ooxml_runtime::Writer) {
                match self { #(#writes)* }
            }
        }
        impl ::ooxml_runtime::BoundChoice for #name {
            fn binding() -> ::ooxml_runtime::ChoiceBinding {
                ::ooxml_runtime::ChoiceBinding { rust: #rust, variants: &[#(#variants),*] }
            }
        }
    })
}
