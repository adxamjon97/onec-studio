//! `xml!`: an element tree written as a tree.
//!
//! ```ignore
//! let doc = xml! {
//!     "mdclass:Configuration"(uuid = id, ..xmlns) {
//!         name { "ExtApi" }                       // text
//!         comment {}                              // <comment/>
//!         containedObjects(classId = c, objectId = o) {}
//!         [feature] { format!("{t}.{n}") }        // a tag name from an expression
//!         ..nodes                                 // splice a Vec<N> (or any iterator of N)
//!         for n in catalogs {
//!             catalogs { format!("Catalog.{n}") }
//!         }
//!         if extension {
//!             objectBelonging { "Adopted" }
//!         }
//!     }
//! };
//! ```
//!
//! A tag is an identifier, a string (`"mdclass:Configuration"`) or `[expr]`.
//! A body is text when it is a literal, a variable, a macro call (`format!(..)`) or
//! `(expr)`; otherwise it holds child elements. `for`/`if` take a variable or `(expr)`.
//! The macro builds a [`N`](super::write::N); writing it (indent, CRLF, escaping) is the
//! serializer's job.

/// One element (see the module docs).
#[macro_export]
macro_rules! xml {
    ($($t:tt)*) => {{
        let mut v: Vec<$crate::tree::write::N> = Vec::new();
        $crate::__xml_items!(v; $($t)*);
        $crate::tree::xml::one(v)
    }};
}

/// Several sibling elements as a `Vec<N>`.
#[macro_export]
macro_rules! xml_list {
    ($($t:tt)*) => {{
        #[allow(unused_mut)]
        let mut v: Vec<$crate::tree::write::N> = Vec::new();
        $crate::__xml_items!(v; $($t)*);
        v
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_items {
    ($v:expr;) => {};
    // ..nodes
    ($v:expr; .. $e:tt $($rest:tt)*) => {
        $v.extend($e);
        $crate::__xml_items!($v; $($rest)*);
    };
    // for x in xs { ... }
    ($v:expr; for $p:pat in $e:tt { $($body:tt)* } $($rest:tt)*) => {
        for $p in $e {
            $crate::__xml_items!($v; $($body)*);
        }
        $crate::__xml_items!($v; $($rest)*);
    };
    // if cond { ... } [else { ... }]
    ($v:expr; if $c:tt { $($a:tt)* } else { $($b:tt)* } $($rest:tt)*) => {
        if $c {
            $crate::__xml_items!($v; $($a)*);
        } else {
            $crate::__xml_items!($v; $($b)*);
        }
        $crate::__xml_items!($v; $($rest)*);
    };
    ($v:expr; if $c:tt { $($a:tt)* } $($rest:tt)*) => {
        if $c {
            $crate::__xml_items!($v; $($a)*);
        }
        $crate::__xml_items!($v; $($rest)*);
    };
    // tag(attrs) { body }
    ($v:expr; $tag:tt ( $($attrs:tt)* ) { $($body:tt)* } $($rest:tt)*) => {
        $v.push({
            #[allow(unused_mut)]
            let mut n = $crate::tree::write::el($crate::__xml_name!($tag), Vec::new(), Vec::new(), None);
            $crate::__xml_attrs!(n; $($attrs)*);
            $crate::__xml_body!(n; $($body)*);
            n
        });
        $crate::__xml_items!($v; $($rest)*);
    };
    // tag { body }
    ($v:expr; $tag:tt { $($body:tt)* } $($rest:tt)*) => {
        $crate::__xml_items!($v; $tag () { $($body)* } $($rest)*);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_name {
    ([$e:expr]) => {
        $e
    };
    ($l:literal) => {
        $l
    };
    ($i:ident) => {
        stringify!($i)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_attrs {
    ($n:ident;) => {};
    ($n:ident; .. $e:expr $(, $($rest:tt)*)?) => {
        $n.attrs.extend($e);
        $crate::__xml_attrs!($n; $($($rest)*)?);
    };
    ($n:ident; $k:tt = $val:expr $(, $($rest:tt)*)?) => {
        $n.attrs.push(($crate::__xml_name!($k).to_string(), ($val).to_string()));
        $crate::__xml_attrs!($n; $($($rest)*)?);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_body {
    ($n:ident;) => {};
    ($n:ident; $l:literal) => { $n.text = Some(($l).to_string()); };
    ($n:ident; $i:ident) => { $n.text = Some(($i).to_string()); };
    ($n:ident; $m:ident ! $args:tt) => { $n.text = Some($m!$args.to_string()); };
    ($n:ident; ($e:expr)) => { $n.text = Some(($e).to_string()); };
    ($n:ident; $($kids:tt)+) => { $crate::__xml_items!(($n.children); $($kids)+); };
}

#[allow(unused_imports)]
pub use crate::{xml, xml_list};

/// The single root of an `xml!` block.
pub fn one(mut v: Vec<super::write::N>) -> super::write::N {
    assert_eq!(v.len(), 1, "xml! must hold exactly one root element");
    v.pop().unwrap()
}

// ---------------------------------------------------------------- xml! { <tag>...</tag> }

/// What may stand in an `{expr}` inside `edtconv_xml::xml!`: text or element(s). The macro is used by tests
/// only for now, so this is compiled for them only.
#[cfg(test)]
pub trait Kid {
    fn add(self, to: &mut super::write::N);
}
#[cfg(test)]
fn add_text(to: &mut super::write::N, t: &str) {
    to.text.get_or_insert_with(String::new).push_str(t);
}
#[cfg(test)]
impl Kid for &str {
    fn add(self, to: &mut super::write::N) {
        add_text(to, self)
    }
}
#[cfg(test)]
impl Kid for String {
    fn add(self, to: &mut super::write::N) {
        add_text(to, &self)
    }
}
#[cfg(test)]
impl Kid for &String {
    fn add(self, to: &mut super::write::N) {
        add_text(to, self)
    }
}
#[cfg(test)]
impl Kid for super::write::N {
    fn add(self, to: &mut super::write::N) {
        to.children.push(self)
    }
}
#[cfg(test)]
impl Kid for Vec<super::write::N> {
    fn add(self, to: &mut super::write::N) {
        to.children.extend(self)
    }
}
#[cfg(test)]
impl Kid for Option<super::write::N> {
    fn add(self, to: &mut super::write::N) {
        to.children.extend(self)
    }
}
#[cfg(test)]
impl<I: Iterator, F: FnMut(I::Item) -> super::write::N> Kid for std::iter::Map<I, F> {
    fn add(self, to: &mut super::write::N) {
        to.children.extend(self)
    }
}

#[cfg(test)]
mod tests {
    use super::super::write::{serialize_eclipse, serialize_edt};

    #[test]
    #[allow(unused_braces)] // `{expr}` is xml! syntax, not a block rustc may drop
    fn real_tags() {
        let id = "u1";
        let names = ["A", "B"];
        let doc = edtconv_xml::xml! {
            <mdclass:Configuration xmlns:mdclass="ns" uuid={id}>
                <name>org.eclipse.Builder</name>
                <comment>""</comment>
                <empty></empty>
                {names.iter().map(|n| edtconv_xml::xml! { <catalogs>{format!("Catalog.{n}")}</catalogs> })}
                <{"dyn"}>"x &lt; y"</{"dyn"}>
            </mdclass:Configuration>
        };
        let s = String::from_utf8(serialize_eclipse(&doc)).unwrap();
        assert_eq!(
            s,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n\
             <mdclass:Configuration xmlns:mdclass=\"ns\" uuid=\"u1\">\r\n\
             \t<name>org.eclipse.Builder</name>\r\n\
             \t<comment></comment>\r\n\
             \t<empty>\r\n\
             \t</empty>\r\n\
             \t<catalogs>Catalog.A</catalogs>\r\n\
             \t<catalogs>Catalog.B</catalogs>\r\n\
             \t<dyn>x &amp;lt; y</dyn>\r\n\
             </mdclass:Configuration>\r\n"
        );
    }

    #[test]
    fn tree() {
        let id = "u1";
        let catalogs = ["A", "B"];
        let extra = vec![xml! { comment {} }];
        let feature = "commonModules";
        let ext = false;
        let doc = xml! {
            "mdclass:Configuration"("xmlns:mdclass" = "ns", uuid = id) {
                name { "Ext&Api" }
                ..extra
                for n in catalogs {
                    catalogs { format!("Catalog.{n}") }
                }
                [feature] { (format!("CommonModule.{}", 1)) }
                if ext { objectBelonging { "Adopted" } } else { kept { id } }
            }
        };
        let s = String::from_utf8(serialize_edt(&doc)).unwrap();
        assert_eq!(
            s,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n\
             <mdclass:Configuration xmlns:mdclass=\"ns\" uuid=\"u1\">\r\n\
             \x20 <name>Ext&amp;Api</name>\r\n\
             \x20 <comment/>\r\n\
             \x20 <catalogs>Catalog.A</catalogs>\r\n\
             \x20 <catalogs>Catalog.B</catalogs>\r\n\
             \x20 <commonModules>CommonModule.1</commonModules>\r\n\
             \x20 <kept>u1</kept>\r\n\
             </mdclass:Configuration>\r\n"
        );
    }
}
