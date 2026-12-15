//! `xml!`: an element tree written as XML.
//!
//! ```ignore
//! let project = xml! {
//!     <projectDescription>
//!         <name>{name}</name>
//!         <comment>""</comment>
//!         <projects></projects>
//!         <natures>
//!             <nature>{format!("com._1c.g5.v8.dt.core.{nature}")}</nature>
//!         </natures>
//!     </projectDescription>
//! };
//! ```
//!
//! * `<a/>` and `<a></a>` are elements without text or children; `<a>""</a>` has empty text.
//! * `"text"` and unquoted words (`<name>org.eclipse.Builder</name>`) are text.
//! * `{expr}` is text (`&str`, `String`), one element (`N`), several (`Vec<N>`,
//!   `Option<N>`, `.map(..)` of elements): whatever [`Kid`] is implemented for.
//! * `attr="value"` and `attr={expr}`; a name may hold `:`, `-` and `.` (`xmlns:mdclass`).
//! * `<{expr}>...</{expr}>` takes the tag name from an expression.
//!
//! The macro builds `crate::tree::write::N`; indent, line ends and escaping are the
//! serializer's job.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Ts;
use quote::quote;
use rstml::node::{KeyedAttribute, Node, NodeAttribute, NodeElement, NodeName};

#[proc_macro]
pub fn xml(input: TokenStream) -> TokenStream {
    match build(input.into()) {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

fn build(input: Ts) -> syn::Result<Ts> {
    let nodes = rstml::parse2(input)?;
    let roots: Vec<&NodeElement<rstml::Infallible>> = nodes
        .iter()
        .filter_map(|n| match n {
            Node::Element(e) => Some(e),
            _ => None,
        })
        .collect();
    match roots.as_slice() {
        [one] => element(*one),
        _ => Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "xml! must hold exactly one root element",
        )),
    }
}

fn name_expr(n: &NodeName) -> Ts {
    match n {
        NodeName::Block(b) => quote! { (#b).to_string() },
        other => {
            let s = other.to_string();
            quote! { #s }
        }
    }
}

fn element(e: &NodeElement<rstml::Infallible>) -> syn::Result<Ts> {
    let name = name_expr(e.name());
    let mut attrs = Vec::new();
    for a in e.attributes() {
        match a {
            NodeAttribute::Attribute(KeyedAttribute { key, .. }) => {
                let k = key.to_string();
                let v = match a {
                    NodeAttribute::Attribute(ka) => ka.value(),
                    _ => None,
                };
                let v = match v {
                    Some(v) => quote! { (#v).to_string() },
                    None => quote! { String::new() },
                };
                attrs.push(quote! { (#k.to_string(), #v) });
            }
            NodeAttribute::Block(b) => {
                return Err(syn::Error::new_spanned(b, "use attr={value}"));
            }
        }
    }
    let mut kids = Vec::new();
    for c in &e.children {
        kids.push(match c {
            Node::Element(k) => {
                let k = element(k)?;
                quote! { crate::tree::xml::Kid::add(#k, &mut __xml_el); }
            }
            Node::Text(t) => {
                let s = t.value_string();
                quote! { crate::tree::xml::Kid::add(#s, &mut __xml_el); }
            }
            Node::RawText(r) => {
                let s = r.to_string_best();
                quote! { crate::tree::xml::Kid::add(#s, &mut __xml_el); }
            }
            Node::Block(b) => quote! { crate::tree::xml::Kid::add(#b, &mut __xml_el); },
            Node::Comment(_) | Node::Doctype(_) => quote! {},
            Node::Fragment(f) => {
                return Err(syn::Error::new_spanned(
                    &f.tag_open,
                    "fragments are not supported",
                ));
            }
            Node::Custom(_) => unreachable!(),
        });
    }
    Ok(quote! {{
        #[allow(unused_mut)]
        let mut __xml_el = crate::tree::write::el(#name, vec![#(#attrs),*], Vec::new(), None);
        #(#kids)*
        __xml_el
    }})
}
