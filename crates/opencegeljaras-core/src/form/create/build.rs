//! Spec to element tree, checking every value as it is placed.
//!
//! One walk both checks and builds, so the rules and the emitted elements
//! cannot drift apart. Child order follows the XSD sequences, never the
//! spec's key order.

use super::rules::{self, Findings, RuleCode};
use super::spec::{
    Adatlap, AlrovatAttributes, AltalanosAdatok, CegformatolFuggoAdatok, CegnevAlrovat,
    EljarasAdatai, JogiKepviseloAdatai, KepviseloAlrovat, KftTagAlrovat, Mellekletek,
    SzekhelyAlrovat, TagoltCim,
};
use super::xml::{Element, Ns};

/// The largest number of entries accepted in one list.
pub const LIST_LIMIT: usize = 1000;

/// `eldontendo:eldontendo` and the inline yes/no enumerations.
pub(super) const IGEN_NEM: &[&str] = &["igen", "nem"];
/// `r13:KépviseletMódja`.
const KEPVISELET_MODJA: &[&str] = &[
    "önálló",
    "együttes",
    "a vezető tisztségviselő képviseleti jogot nem gyakorol",
];
/// `r0109:SzavazatiJogMértéke`.
const SZAVAZATI_JOG: &[&str] = &[
    "A szavazati jog mértéke meghaladja az 50%-ot",
    "A szavazati jog mértéke minősített többségű befolyást biztosít",
];

/// The checking builder. Pointers are passed down explicitly; only the
/// findings are shared state.
pub struct Builder {
    pub findings: Findings,
}

/// Join a JSON Pointer and one key or index. Keys are fixed ASCII names, so
/// no `~` or `/` escaping is ever needed.
pub(super) fn at(pointer: &str, key: impl std::fmt::Display) -> String {
    format!("{pointer}/{key}")
}

impl Builder {
    /// A `cjszoveg` value with an optional `maxLength`.
    pub(super) fn text(
        &mut self,
        ns: Ns,
        name: &'static str,
        pointer: &str,
        value: &str,
        max: Option<usize>,
    ) -> Element {
        if !rules::is_cjszoveg(value) {
            self.findings.push(pointer, RuleCode::InvalidCharacters);
        }
        if max.is_some_and(|max| rules::length(value) > max) {
            self.findings.push(pointer, RuleCode::TooLong);
        }
        Element::text(ns, name, value)
    }

    /// An optional `cjszoveg` value appended to `children`.
    pub(super) fn opt_text(
        &mut self,
        children: &mut Vec<Element>,
        ns: Ns,
        name: &'static str,
        pointer: &str,
        value: Option<&String>,
        max: Option<usize>,
    ) {
        if let Some(value) = value {
            children.push(self.text(ns, name, pointer, value, max));
        }
    }

    /// A value restricted by a fixed pattern check.
    pub(super) fn pattern(
        &mut self,
        ns: Ns,
        name: &'static str,
        pointer: &str,
        value: &str,
        ok: fn(&str) -> bool,
    ) -> Element {
        if !ok(value) {
            self.findings.push(pointer, RuleCode::InvalidFormat);
        }
        Element::text(ns, name, value)
    }

    /// A value restricted by an enumeration.
    pub(super) fn choice(
        &mut self,
        ns: Ns,
        name: &'static str,
        pointer: &str,
        value: &str,
        allowed: &[&str],
    ) -> Element {
        if !allowed.contains(&value) {
            self.findings.push(pointer, RuleCode::NotAllowed);
        }
        Element::text(ns, name, value)
    }

    /// An optional enumerated value appended to `children`.
    pub(super) fn opt_choice(
        &mut self,
        children: &mut Vec<Element>,
        ns: Ns,
        name: &'static str,
        pointer: &str,
        value: Option<&String>,
        allowed: &[&str],
    ) {
        if let Some(value) = value {
            children.push(self.choice(ns, name, pointer, value, allowed));
        }
    }

    /// An optional `xs:date` appended to `children`.
    pub(super) fn opt_date(
        &mut self,
        children: &mut Vec<Element>,
        ns: Ns,
        name: &'static str,
        pointer: &str,
        value: Option<&String>,
    ) {
        if let Some(value) = value {
            if !rules::is_date(value) {
                self.findings.push(pointer, RuleCode::InvalidDate);
            }
            children.push(Element::text(ns, name, value.as_str()));
        }
    }

    /// Check a list's cardinality; the entries are walked by the caller.
    pub(super) fn list_size<T>(&mut self, pointer: &str, list: &[T]) {
        if list.is_empty() {
            self.findings.push(pointer, RuleCode::EmptyList);
        }
        if list.len() > LIST_LIMIT {
            self.findings.push(pointer, RuleCode::TooMany);
        }
    }

    /// `tc:TagoltCím` in schema order.
    pub fn tagolt_cim(&mut self, pointer: &str, cim: &TagoltCim) -> Element {
        let mut children = Vec::new();
        if let Some(orszag) = &cim.orszag {
            children.push(self.pattern(
                Ns::Orszag,
                "Ország",
                &at(pointer, "orszag"),
                orszag,
                rules::is_country,
            ));
        }
        self.opt_text(
            &mut children,
            Ns::Tc,
            "Irsz",
            &at(pointer, "irsz"),
            cim.irsz.as_ref(),
            Some(20),
        );
        children.push(self.text(Ns::Tc, "Hely", &at(pointer, "hely"), &cim.hely, Some(64)));
        let rest: [(&'static str, &str, Option<&String>, usize); 8] = [
            ("Ker", "ker", cim.ker.as_ref(), 64),
            ("Terület", "terulet", cim.terulet.as_ref(), 64),
            ("Jelleg", "jelleg", cim.jelleg.as_ref(), 32),
            ("Hsz", "hsz", cim.hsz.as_ref(), 50),
            ("Épület", "epulet", cim.epulet.as_ref(), 16),
            ("Lépcsőház", "lepcsohaz", cim.lepcsohaz.as_ref(), 16),
            ("Szint", "szint", cim.szint.as_ref(), 16),
            ("Ajtó", "ajto", cim.ajto.as_ref(), 16),
        ];
        for (name, key, value, max) in rest {
            self.opt_text(
                &mut children,
                Ns::Tc,
                name,
                &at(pointer, key),
                value,
                Some(max),
            );
        }
        Element::parent(Ns::Tc, "TagoltCím", children)
    }

    /// `vk:Adatlap`.
    pub fn adatlap(&mut self, cegjegyzekszam: &str, adatlap: &Adatlap) -> Element {
        let pointer = "/adatlap";
        let mut children = vec![
            Element::text(Ns::Cgjsz, "Cégjegyzékszám", cegjegyzekszam),
            self.text(Ns::Nev, "Név", &at(pointer, "nev"), &adatlap.nev, None),
            self.tagolt_cim(&at(pointer, "tagolt_cim"), &adatlap.tagolt_cim),
        ];
        if let Some(amount) = adatlap.koltsegterites_osszeg {
            children.push(Element::text(
                Ns::Ko,
                "KöltségtérítésÖsszeg",
                amount.to_string(),
            ));
        }
        if let Some(amount) = adatlap.illetek_osszeg {
            children.push(Element::text(Ns::Io, "IlletékÖsszeg", amount.to_string()));
        }
        if let Some(eljaras) = &adatlap.eljaras_adatai {
            children.push(self.eljaras_adatai(&at(pointer, "eljaras_adatai"), eljaras));
        }
        if let Some(mellekletek) = &adatlap.mellekletek {
            children.push(self.mellekletek(&at(pointer, "mellekletek"), mellekletek));
        }
        children.push(self.jogi_kepviselo(
            &at(pointer, "jogi_kepviselo_adatai"),
            &adatlap.jogi_kepviselo_adatai,
        ));
        Element::parent(Ns::Vk, "Adatlap", children)
    }

    fn eljaras_adatai(&mut self, pointer: &str, eljaras: &EljarasAdatai) -> Element {
        let mut children = Vec::new();
        if let Some(hatarozat) = &eljaras.nevfoglalasi_hatarozat {
            children.push(self.pattern(
                Ns::Nfh,
                "NévfoglalásiHatározat",
                &at(pointer, "nevfoglalasi_hatarozat"),
                hatarozat,
                rules::is_nevfoglalasi_hatarozat,
            ));
        }
        let flags: [(Ns, &'static str, &str, Option<&String>); 7] = [
            (
                Ns::Vk,
                "IsmételtBenyújtás",
                "ismetelt_benyujtas",
                eljaras.ismetelt_benyujtas.as_ref(),
            ),
            (
                Ns::An,
                "ÁtalakulásNapja",
                "atalakulas_napja",
                eljaras.atalakulas_napja.as_ref(),
            ),
            (
                Ns::Vk,
                "RtTőzsdeiBevezetésCsakTőkeemelés",
                "rt_tozsdei_bevezetes_csak_tokeemeles",
                eljaras.rt_tozsdei_bevezetes_csak_tokeemeles.as_ref(),
            ),
            (
                Ns::Vk,
                "KftJegyzettTőke",
                "kft_jegyzett_toke",
                eljaras.kft_jegyzett_toke.as_ref(),
            ),
            (
                Ns::Vk,
                "RtTőzsdeiBevezetés",
                "rt_tozsdei_bevezetes",
                eljaras.rt_tozsdei_bevezetes.as_ref(),
            ),
            (
                Ns::Vk,
                "RtTőzsdeiBevezetésIgazolása",
                "rt_tozsdei_bevezetes_igazolasa",
                eljaras.rt_tozsdei_bevezetes_igazolasa.as_ref(),
            ),
            (
                Ns::Oe,
                "OnlineEljárás",
                "online_eljaras",
                eljaras.online_eljaras.as_ref(),
            ),
        ];
        for (ns, name, key, value) in flags {
            self.opt_choice(&mut children, ns, name, &at(pointer, key), value, IGEN_NEM);
        }
        Element::parent(Ns::Vk, "EljárásAdatai", children)
    }

    pub(super) fn mellekletek(&mut self, pointer: &str, mellekletek: &Mellekletek) -> Element {
        let mut children = Vec::new();
        if let Some(count) = mellekletek.mellekletek_szama {
            children.push(Element::text(
                Ns::Melleklet,
                "MellékletekSzáma",
                count.to_string(),
            ));
        }
        let list = at(pointer, "melleklet");
        self.list_size(&list, &mellekletek.melleklet);
        for (index, melleklet) in mellekletek.melleklet.iter().take(LIST_LIMIT).enumerate() {
            let entry = at(&list, index);
            let mut fields = vec![self.text(
                Ns::Melleklet,
                "Megnevezés",
                &at(&entry, "megnevezes"),
                &melleklet.megnevezes,
                None,
            )];
            self.opt_text(
                &mut fields,
                Ns::Melleklet,
                "Nyelv",
                &at(&entry, "nyelv"),
                melleklet.nyelv.as_ref(),
                None,
            );
            children.push(Element::parent(Ns::Melleklet, "Melléklet", fields));
        }
        Element::parent(Ns::Melleklet, "Mellékletek", children)
    }

    pub(super) fn jogi_kepviselo(&mut self, pointer: &str, jka: &JogiKepviseloAdatai) -> Element {
        let mut children = vec![self.text(Ns::Nev, "Név", &at(pointer, "nev"), &jka.nev, None)];
        self.opt_text(
            &mut children,
            Ns::Jka,
            "MunkáltatóNeve",
            &at(pointer, "munkaltato_neve"),
            jka.munkaltato_neve.as_ref(),
            None,
        );
        children.push(self.tagolt_cim(&at(pointer, "tagolt_cim"), &jka.tagolt_cim));
        children.push(self.pattern(
            Ns::Email,
            "E-mail",
            &at(pointer, "e_mail"),
            &jka.e_mail,
            rules::is_email,
        ));
        self.opt_text(
            &mut children,
            Ns::Jka,
            "Telefon",
            &at(pointer, "telefon"),
            jka.telefon.as_ref(),
            None,
        );
        self.opt_text(
            &mut children,
            Ns::Jka,
            "KamaraiAzonosítóSzám",
            &at(pointer, "kamarai_azonosito_szam"),
            jka.kamarai_azonosito_szam.as_ref(),
            Some(20),
        );
        Element::parent(Ns::Jka, "JogiKépviselőAdatai", children)
    }

    /// Wrap already-built children in one `Alrovat` carrying the `alrovat`
    /// attribute group. Each rovat builder places its own
    /// `VáltozásIdőpontja`, because its position differs between rovatok.
    pub(super) fn alrovat(
        &mut self,
        ns: Ns,
        pointer: &str,
        attributes: &AlrovatAttributes,
        children: Vec<Element>,
    ) -> Element {
        let mut element = Element::parent(ns, "Alrovat", children);
        if let Some(sorszam) = attributes.sorszam {
            element = element.with("sorszám", sorszam.to_string());
        }
        if let Some(aktualis) = &attributes.aktualis_sorszam {
            if !rules::is_aktualis_sorszam(aktualis) {
                self.findings.push(
                    &at(&at(pointer, "alrovat"), "aktualis_sorszam"),
                    RuleCode::InvalidFormat,
                );
            }
            element = element.with("AktuálisSorszám", aktualis.as_str());
        }
        if let Some(torolve) = attributes.torolve {
            element = element.with("Törölve", torolve.to_string());
        }
        if let Some(modositva) = attributes.modositva {
            element = element.with("Módosítva", modositva.to_string());
        }
        element
    }

    /// A rovat element holding a non-empty list of `Alrovat` entries.
    pub(super) fn rovat<T>(
        &mut self,
        pointer: &str,
        list: &[T],
        head: (Ns, &'static str, &'static str, &'static str),
        mut entry: impl FnMut(&mut Self, &str, &T) -> Element,
    ) -> Element {
        let (ns, name, rovat, fejlec) = head;
        self.list_size(pointer, list);
        let alrovatok = list
            .iter()
            .take(LIST_LIMIT)
            .enumerate()
            .map(|(index, item)| entry(self, &at(pointer, index), item))
            .collect();
        Element::parent(ns, name, alrovatok)
            .with("rovat", rovat)
            .with("fejléc", fejlec)
    }

    /// `vk:ÁltalánosAdatok`: r2, r5, r13 in schema order.
    pub fn altalanos_adatok(&mut self, adatok: &AltalanosAdatok) -> Element {
        let pointer = "/altalanos_adatok";
        let mut children = Vec::new();
        if let Some(list) = &adatok.cegnev {
            children.push(self.rovat(
                &at(pointer, "cegnev"),
                list,
                (Ns::R2, "Cégnév", "2", "A cég elnevezése"),
                Self::cegnev,
            ));
        }
        if let Some(list) = &adatok.ceg_szekhelye {
            children.push(self.rovat(
                &at(pointer, "ceg_szekhelye"),
                list,
                (Ns::R5, "CégSzékhelye", "5", "A cég székhelye"),
                Self::szekhely,
            ));
        }
        if let Some(list) = &adatok.kepviseletre_jogosultak {
            children.push(self.rovat(
                &at(pointer, "kepviseletre_jogosultak"),
                list,
                (
                    Ns::R13,
                    "KépviseletreJogosultak",
                    "13",
                    "A képviseletre jogosult(ak) adatai",
                ),
                Self::kepviselo,
            ));
        }
        if children.is_empty() {
            self.findings.push(pointer, RuleCode::SectionEmpty);
        }
        Element::parent(Ns::Vk, "ÁltalánosAdatok", children)
    }

    /// `vk:CégformátólFüggőAdatok`: r0109.
    pub fn cegformatol_fuggo(
        &mut self,
        cegforma: &str,
        adatok: &CegformatolFuggoAdatok,
    ) -> Element {
        let pointer = "/cegformatol_fuggo_adatok";
        let mut children = Vec::new();
        if let Some(list) = &adatok.kft_tagok_adatai {
            let list_pointer = at(pointer, "kft_tagok_adatai");
            if cegforma != "09" {
                self.findings
                    .push(&list_pointer, RuleCode::RovatNotForCegforma);
            }
            children.push(self.rovat(
                &list_pointer,
                list,
                (Ns::R0109, "KftTagokAdatai", "1(09)", "A tag(ok) adatai"),
                Self::kft_tag,
            ));
        }
        if children.is_empty() {
            self.findings.push(pointer, RuleCode::SectionEmpty);
        }
        Element::parent(Ns::Vk, "CégformátólFüggőAdatok", children)
    }

    pub(super) fn cegnev(&mut self, pointer: &str, entry: &CegnevAlrovat) -> Element {
        let mut children = vec![self.text(Ns::Nev, "Név", &at(pointer, "nev"), &entry.nev, None)];
        self.opt_text(
            &mut children,
            Ns::R2,
            "KormányhatározatSzáma",
            &at(pointer, "kormanyhatarozat_szama"),
            entry.kormanyhatarozat_szama.as_ref(),
            Some(50),
        );
        self.opt_date(
            &mut children,
            Ns::Vi,
            "VáltozásIdőpontja",
            &at(pointer, "valtozas_idopontja"),
            entry.valtozas_idopontja.as_ref(),
        );
        self.alrovat(Ns::R2, pointer, &entry.alrovat, children)
    }

    pub(super) fn szekhely(&mut self, pointer: &str, entry: &SzekhelyAlrovat) -> Element {
        let mut children = vec![self.tagolt_cim(&at(pointer, "tagolt_cim"), &entry.tagolt_cim)];
        self.opt_date(
            &mut children,
            Ns::Vi,
            "VáltozásIdőpontja",
            &at(pointer, "valtozas_idopontja"),
            entry.valtozas_idopontja.as_ref(),
        );
        self.alrovat(Ns::R5, pointer, &entry.alrovat, children)
    }

    pub(super) fn kepviselo(&mut self, pointer: &str, entry: &KepviseloAlrovat) -> Element {
        let mut children = vec![self.choice(
            Ns::R13,
            "KépviseletMódja",
            &at(pointer, "kepviselet_modja"),
            &entry.kepviselet_modja,
            KEPVISELET_MODJA,
        )];
        self.opt_choice(
            &mut children,
            Ns::R13,
            "MeghatározóAláíró",
            &at(pointer, "meghatarozo_alairo"),
            entry.meghatarozo_alairo.as_ref(),
            IGEN_NEM,
        );
        self.opt_text(
            &mut children,
            Ns::R13,
            "MásikAláíróNeve",
            &at(pointer, "masik_alairo_neve"),
            entry.masik_alairo_neve.as_ref(),
            Some(512),
        );
        children.push(self.tisztseg(&at(pointer, "tisztseg"), &entry.tisztseg));
        children.push(self.termeszetes_szemely(
            &at(pointer, "termeszetes_szemely"),
            &entry.termeszetes_szemely,
        ));
        if let Some(cegmutato) = &entry.cegmutato {
            children.push(self.cegmutato(&at(pointer, "cegmutato"), cegmutato));
        }
        self.opt_choice(
            &mut children,
            Ns::R13,
            "CímpéldányCsatolva",
            &at(pointer, "cimpeldany_csatolva"),
            entry.cimpeldany_csatolva.as_ref(),
            IGEN_NEM,
        );
        if let Some(jogviszony) = &entry.jogviszony {
            children.push(self.jogviszony(&at(pointer, "jogviszony"), jogviszony));
        }
        self.opt_date(
            &mut children,
            Ns::Vi,
            "VáltozásIdőpontja",
            &at(pointer, "valtozas_idopontja"),
            entry.valtozas_idopontja.as_ref(),
        );
        self.alrovat(Ns::R13, pointer, &entry.alrovat, children)
    }

    pub(super) fn kft_tag(&mut self, pointer: &str, entry: &KftTagAlrovat) -> Element {
        let mut children = Vec::new();
        self.opt_choice(
            &mut children,
            Ns::R0109,
            "SzavazatiJogMértéke",
            &at(pointer, "szavazati_jog_merteke"),
            entry.szavazati_jog_merteke.as_ref(),
            SZAVAZATI_JOG,
        );
        match (&entry.termeszetes_szemely, &entry.cegmutato) {
            (Some(szemely), None) => children
                .push(self.termeszetes_szemely(&at(pointer, "termeszetes_szemely"), szemely)),
            (None, Some(cegmutato)) => {
                children.push(self.cegmutato(&at(pointer, "cegmutato"), cegmutato))
            }
            (Some(_), Some(_)) => self.findings.push(pointer, RuleCode::ChoiceConflict),
            (None, None) => self.findings.push(pointer, RuleCode::ChoiceMissing),
        }
        self.opt_choice(
            &mut children,
            Ns::R0109,
            "KözösKépviselő",
            &at(pointer, "kozos_kepviselo"),
            entry.kozos_kepviselo.as_ref(),
            IGEN_NEM,
        );
        if let Some(jogviszony) = &entry.jogviszony {
            children.push(self.jogviszony(&at(pointer, "jogviszony"), jogviszony));
        }
        self.opt_date(
            &mut children,
            Ns::Vi,
            "VáltozásIdőpontja",
            &at(pointer, "valtozas_idopontja"),
            entry.valtozas_idopontja.as_ref(),
        );
        self.opt_choice(
            &mut children,
            Ns::Bv,
            "BizalmiVagyonkezelő",
            &at(pointer, "bizalmi_vagyonkezelo"),
            entry.bizalmi_vagyonkezelo.as_ref(),
            IGEN_NEM,
        );
        if let Some(szam) = &entry.egyeni_vallalkozoi_nyilvantartasi_szam {
            children.push(self.pattern(
                Ns::Evnysz,
                "EgyéniVállalkozóiNyilvántartásiSzám",
                &at(pointer, "egyeni_vallalkozoi_nyilvantartasi_szam"),
                szam,
                rules::is_ev_nyilvantartasi_szam,
            ));
        }
        self.alrovat(Ns::R0109, pointer, &entry.alrovat, children)
    }
}
