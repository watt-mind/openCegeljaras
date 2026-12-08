//! A tiny element tree and its deterministic serialiser.
//!
//! Every namespace the writer can emit is listed once in [`Ns`], with the
//! prefix the official variant schema uses. The root declares exactly the
//! namespaces that occur in the tree, in this table's order, so the output
//! depends only on the tree.

/// Shared namespace stem of every cégnyomtatvány schema.
const BASE: &str = "http://schema.e-cegjegyzek.hu/schema/cegnyomtatvany/";

macro_rules! namespaces {
    ($($variant:ident => $prefix:literal, $path:literal;)*) => {
        /// A namespace the writer can emit, in declaration order.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Ns { $($variant,)* }

        impl Ns {
            /// Every namespace in declaration order.
            pub const ALL: &'static [Ns] = &[$(Ns::$variant,)*];

            /// The prefix used for this namespace.
            #[must_use]
            pub fn prefix(self) -> &'static str {
                match self { $(Ns::$variant => $prefix,)* }
            }

            /// The namespace path below the shared stem, `#` included.
            fn path(self) -> &'static str {
                match self { $(Ns::$variant => $path,)* }
            }
        }
    };
}

namespaces! {
    N => "n", "cegnyomtatvany-20260101#";
    Vk => "vk", "valtozasbejegyzesiKerelem-20240101#";
    Ck => "ck", "cegbejegyzesiKerelem-20260101#";
    Cgjsz => "cgjsz", "common/basic/cegjegyzekszam-20210101#";
    Nev => "nev", "common/simple/nev-20210101#";
    Tc => "tc", "common/complex/tagoltCim-20210101#";
    Orszag => "orszag", "common/basic/orszag-20210101#";
    Ko => "ko", "adatlap/koltsegteritesOsszeg-20210101#";
    Io => "io", "adatlap/illetekOsszeg-20210101#";
    Nfh => "nfh", "adatlap/nevfoglalasiHatarozat-20210401#";
    An => "an", "adatlap/atalakulasNapja-20210101#";
    Oe => "oe", "adatlap/onlineEljaras-20220901#";
    Melleklet => "melleklet", "adatlap/mellekletek-20210101#";
    Afa => "afa", "adatlap/afaNyilatkozat-20240101#";
    Jka => "jka", "adatlap/jogiKepviseloAdatai-20210101#";
    Email => "email", "common/simple/email-20221001#";
    R1 => "r1", "altalanosAdatok/cegforma-20260101#";
    R2 => "r2", "altalanosAdatok/cegnev-20210101#";
    R5 => "r5", "altalanosAdatok/cegSzekhelye-20210101#";
    R8 => "r8", "altalanosAdatok/alapitoOkiratKelte-20210101#";
    R9 => "r9", "altalanosAdatok/cegTevekenysegiKore-20250101#";
    Teaor => "teaor", "common/basic/teaor25-20250101#";
    R11 => "r11", "altalanosAdatok/jegyzettToke-20221001#";
    Pn => "pn", "common/basic/penznem-20210101#";
    R13 => "r13", "altalanosAdatok/kepviseletreJogosultak-20230820#";
    R45 => "r45", "altalanosAdatok/elektronikusElerhetoseg-20221001#";
    R0109 => "r0109", "cegformatolFuggoAdatok/kftTagokAdatai-20230820#";
    Tisztseg => "tisztseg", "common/complex/tisztseg-20210101#";
    Tsz => "tsz", "common/simple/termeszetesSzemely-20230820#";
    Szm => "szm", "common/complex/szemelymutato-20210101#";
    Anev => "anev", "common/simple/anyjaNeve-20210101#";
    Aj => "aj", "common/basic/adoazonositoJel-20210101#";
    Naj => "naj", "common/basic/nincsAdoazonositoJel-20210101#";
    Cm => "cm", "common/complex/cegmutato-20210401#";
    Ca => "ca", "common/complex/cegAzonosito-20210401#";
    Euid => "euid", "common/basic/euid-20210101#";
    Jv => "jv", "common/basic/jogviszony-20210101#";
    Vi => "vi", "common/basic/valtozasIdopontja-20210101#";
    Bv => "bv", "common/simple/bizalmiVagyonkezelo-20210101#";
    Evnysz => "evnysz", "common/basic/egyeniVallalkozoNyilvantartasiSzam-20210101#";
}

impl Ns {
    /// The full namespace URI.
    #[must_use]
    pub fn uri(self) -> String {
        format!("{BASE}{}", self.path())
    }
}

/// One element: a qualified name, unqualified attributes, and either text
/// or element children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub ns: Ns,
    pub name: &'static str,
    pub attributes: Vec<(&'static str, String)>,
    pub content: Content,
}

/// Simple or element-only content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Text(String),
    Children(Vec<Element>),
}

impl Element {
    /// An element with element-only content.
    #[must_use]
    pub fn parent(ns: Ns, name: &'static str, children: Vec<Element>) -> Self {
        Self {
            ns,
            name,
            attributes: Vec::new(),
            content: Content::Children(children),
        }
    }

    /// An element with simple content.
    #[must_use]
    pub fn text(ns: Ns, name: &'static str, text: impl Into<String>) -> Self {
        Self {
            ns,
            name,
            attributes: Vec::new(),
            content: Content::Text(text.into()),
        }
    }

    /// Append one unqualified attribute.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.attributes.push((name, value.into()));
        self
    }

    fn collect_namespaces(&self, used: &mut [bool]) {
        used[self.ns as usize] = true;
        if let Content::Children(children) = &self.content {
            for child in children {
                child.collect_namespaces(used);
            }
        }
    }
}

/// Escape text content: `&`, `<`, and `>`.
fn escape_text(text: &str, out: &mut String) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(character),
        }
    }
}

/// Escape a double-quoted attribute value.
fn escape_attribute(text: &str, out: &mut String) {
    for character in text.chars() {
        match character {
            '"' => out.push_str("&quot;"),
            _ => escape_text(character.encode_utf8(&mut [0; 4]), out),
        }
    }
}

fn write_element(element: &Element, depth: usize, declarations: &str, out: &mut String) {
    let indent = "  ".repeat(depth);
    out.push_str(&indent);
    out.push('<');
    out.push_str(element.ns.prefix());
    out.push(':');
    out.push_str(element.name);
    out.push_str(declarations);
    for (name, value) in &element.attributes {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape_attribute(value, out);
        out.push('"');
    }
    out.push('>');
    match &element.content {
        Content::Text(text) => escape_text(text, out),
        Content::Children(children) => {
            out.push('\n');
            for child in children {
                write_element(child, depth + 1, "", out);
            }
            out.push_str(&indent);
        }
    }
    out.push_str("</");
    out.push_str(element.ns.prefix());
    out.push(':');
    out.push_str(element.name);
    out.push_str(">\n");
}

/// The producer comment: the program name and the crate version.
pub(crate) const PRODUCER_COMMENT: &str = concat!(
    "<!-- Program: openCegeljaras ",
    env!("CARGO_PKG_VERSION"),
    " -->"
);

/// Serialise a document: the XML declaration, the official stylesheet
/// instruction, the producer comment, then `root` declaring every namespace
/// used anywhere in the tree.
#[must_use]
pub fn serialise(root: &Element) -> String {
    let mut used = vec![false; Ns::ALL.len()];
    root.collect_namespaces(&mut used);
    let mut declarations = String::new();
    for ns in Ns::ALL.iter().filter(|ns| used[**ns as usize]) {
        declarations.push_str("\n    xmlns:");
        declarations.push_str(ns.prefix());
        declarations.push_str("=\"");
        declarations.push_str(&ns.uri());
        declarations.push('"');
    }
    if root.ns == Ns::N {
        // The portal rejects a wrapper whose root does not name its schema,
        // even when the form conforms to it.
        declarations.push_str("\n    xmlns:xsi=\"");
        declarations.push_str(crate::form::tree::XSI_NAMESPACE);
        declarations.push_str("\"\n    xsi:schemaLocation=\"");
        declarations.push_str(crate::form::WRAPPER_NAMESPACE);
        declarations.push(' ');
        declarations.push_str(crate::form::WRAPPER_SCHEMA);
        declarations.push('"');
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<?xml-stylesheet type=\"text/xsl\" href=\"");
    out.push_str(crate::form::OFFICIAL_STYLESHEET);
    out.push_str("\" ?>\n");
    out.push_str(PRODUCER_COMMENT);
    out.push('\n');
    write_element(root, 0, &declarations, &mut out);
    out
}
