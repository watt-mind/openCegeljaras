//! The registration request (cégbejegyzési kérelem) for a Kft founded by
//! its members: spec to element tree, checking every value as it is placed.
//!
//! Shared sections (addresses, attorney, attachments, rovat 2, 5, 13 and
//! 1(09)) go through the change-registration builder, so both forms apply
//! the same checks. Only cégforma `09` is accepted: the other company forms
//! need rovatok this module does not write.

pub mod spec;
mod teaor;

#[cfg(test)]
mod tests;

use super::build::{Builder, IGEN_NEM, LIST_LIMIT, at};
use super::rules::{self, RuleCode};
use super::spec::KftTagAlrovat;
use super::xml::{Element, Ns};
use spec::{
    AfaNyilatkozat, AltalanosAdatok, ElerhetosegAlrovat, EljarasAdatai, FoundingSpec,
    JegyzettTokeAlrovat, OkiratKelteAlrovat, Tevekenyseg, TevekenysegiKor,
};

/// The founding variant name used in the spec's `form` key.
pub const VARIANT: &str = "cegbejegyzesi_kerelem";
/// The only company form a founding spec may name.
const KFT: &str = "09";
/// `r1:CégformaMegnevezés` for a Kft.
const KFT_MEGNEVEZES: &str = "09 Korlátolt felelősségű társaság";
/// Ptk. 3:161. § (1): the smallest contribution of one member, in forints.
const MIN_TORZSBETET: u64 = 100_000;
/// Ptk. 3:161. § (4): the smallest registered capital, in forints.
const MIN_TORZSTOKE: u64 = 3_000_000;

/// `afa:ÁfaNyilatkozat` points: element name, spec key, allowed values.
type Point<'a> = (
    &'static str,
    &'static str,
    Option<&'a String>,
    &'static [&'static str],
);

/// The root element and section ids of a checked founding spec. Findings
/// land in `builder`; the caller refuses the tree when there are any.
pub fn build(builder: &mut Builder, spec: FoundingSpec) -> Element {
    if spec.cegforma != KFT {
        builder.findings.push("/cegforma", RuleCode::NotAllowed);
    }
    let adatlap = builder.founding_adatlap(&spec.adatlap);
    let altalanos = builder.founding_altalanos(&spec.altalanos_adatok);

    let pointer = "/cegformatol_fuggo_adatok/kft_tagok_adatai";
    let (contributions, members): (Vec<u64>, Vec<KftTagAlrovat>) = spec
        .cegformatol_fuggo_adatok
        .kft_tagok_adatai
        .into_iter()
        .map(spec::AlapitoKftTag::into_parts)
        .unzip();
    let tagok = builder.rovat(
        pointer,
        &members,
        (Ns::R0109, "KftTagokAdatai", "1(09)", "A tag(ok) adatai"),
        Builder::kft_tag,
    );
    builder.capital(
        pointer,
        &contributions,
        &spec.altalanos_adatok.jegyzett_toke,
    );
    let fuggo = Element::parent(Ns::Ck, "CégformátólFüggőAdatok", vec![tagok]);

    Element::parent(
        Ns::Ck,
        "CégbejegyzésiKérelem",
        vec![adatlap, altalanos, fuggo],
    )
    .with("Cégforma", spec.cegforma)
}

impl Builder {
    /// `ck:Adatlap` in schema order.
    fn founding_adatlap(&mut self, adatlap: &spec::Adatlap) -> Element {
        let pointer = "/adatlap";
        let kerelmezo = at(pointer, "kerelmezo_adatai");
        let mut children = vec![Element::parent(
            Ns::Ck,
            "KérelmezőAdatai",
            vec![
                self.text(
                    Ns::Nev,
                    "Név",
                    &at(&kerelmezo, "nev"),
                    &adatlap.kerelmezo_adatai.nev,
                    None,
                ),
                self.tagolt_cim(
                    &at(&kerelmezo, "tagolt_cim"),
                    &adatlap.kerelmezo_adatai.tagolt_cim,
                ),
            ],
        )];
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
            children.push(self.founding_eljaras(&at(pointer, "eljaras_adatai"), eljaras));
        }
        if let Some(mellekletek) = &adatlap.mellekletek {
            children.push(self.mellekletek(&at(pointer, "mellekletek"), mellekletek));
        }
        children.push(self.afa(&at(pointer, "afa_nyilatkozat"), &adatlap.afa_nyilatkozat));
        children.push(self.jogi_kepviselo(
            &at(pointer, "jogi_kepviselo_adatai"),
            &adatlap.jogi_kepviselo_adatai,
        ));
        Element::parent(Ns::Ck, "Adatlap", children)
    }

    fn founding_eljaras(&mut self, pointer: &str, eljaras: &EljarasAdatai) -> Element {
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
        self.opt_choice(
            &mut children,
            Ns::Ck,
            "Szerződésminta",
            &at(pointer, "szerzodesminta"),
            eljaras.szerzodesminta.as_ref(),
            IGEN_NEM,
        );
        if let Some(szam) = &eljaras.cegjegyzekszam {
            children.push(self.pattern(
                Ns::Cgjsz,
                "Cégjegyzékszám",
                &at(pointer, "cegjegyzekszam"),
                szam,
                rules::is_cegjegyzekszam,
            ));
        }
        self.opt_choice(
            &mut children,
            Ns::An,
            "ÁtalakulásNapja",
            &at(pointer, "atalakulas_napja"),
            eljaras.atalakulas_napja.as_ref(),
            IGEN_NEM,
        );
        self.opt_choice(
            &mut children,
            Ns::Oe,
            "OnlineEljárás",
            &at(pointer, "online_eljaras"),
            eljaras.online_eljaras.as_ref(),
            IGEN_NEM,
        );
        Element::parent(Ns::Ck, "EljárásAdatai", children)
    }

    /// `afa:ÁfaNyilatkozat`: every point optional, each from its enumeration.
    fn afa(&mut self, pointer: &str, afa: &AfaNyilatkozat) -> Element {
        let points: [Point<'_>; 34] = [
            ("a-pont", "a_pont", afa.a_pont.as_ref(), &["1", "2", "3"]),
            ("b-pont-1", "b_pont_1", afa.b_pont_1.as_ref(), &["1"]),
            ("b-pont-G", "b_pont_g", afa.b_pont_g.as_ref(), &["G", "g"]),
            ("b-pont-H", "b_pont_h", afa.b_pont_h.as_ref(), &["H", "h"]),
            ("b-pont-I", "b_pont_i", afa.b_pont_i.as_ref(), &["I", "i"]),
            ("b-pont-J", "b_pont_j", afa.b_pont_j.as_ref(), &["J", "j"]),
            ("b-pont-K", "b_pont_k", afa.b_pont_k.as_ref(), &["K", "k"]),
            ("b-pont-L", "b_pont_l", afa.b_pont_l.as_ref(), &["L", "l"]),
            ("b-pont-M", "b_pont_m", afa.b_pont_m.as_ref(), &["M", "m"]),
            ("b-pont-R", "b_pont_r", afa.b_pont_r.as_ref(), &["R", "r"]),
            ("b-pont-N", "b_pont_n", afa.b_pont_n.as_ref(), &["N", "n"]),
            ("b-pont-S", "b_pont_s", afa.b_pont_s.as_ref(), &["S", "s"]),
            ("b-pont-T", "b_pont_t", afa.b_pont_t.as_ref(), &["T", "t"]),
            ("b-pont-V", "b_pont_v", afa.b_pont_v.as_ref(), &["V", "v"]),
            ("b-pont-P", "b_pont_p", afa.b_pont_p.as_ref(), &["P", "p"]),
            ("c-pont-6", "c_pont_6", afa.c_pont_6.as_ref(), &["6"]),
            ("c-pont-2", "c_pont_2", afa.c_pont_2.as_ref(), &["2"]),
            ("c-pont-7", "c_pont_7", afa.c_pont_7.as_ref(), &["7"]),
            ("c-pont-8", "c_pont_8", afa.c_pont_8.as_ref(), &["8"]),
            ("c-pont-5", "c_pont_5", afa.c_pont_5.as_ref(), &["5"]),
            ("e-pont-1", "e_pont_1", afa.e_pont_1.as_ref(), &["1"]),
            ("e-pont-8", "e_pont_8", afa.e_pont_8.as_ref(), &["8"]),
            ("e-pont-9", "e_pont_9", afa.e_pont_9.as_ref(), &["9"]),
            ("e-pont-7", "e_pont_7", afa.e_pont_7.as_ref(), &["7"]),
            (
                "f-pont-penzforgalom",
                "f_pont_penzforgalom",
                afa.f_pont_penzforgalom.as_ref(),
                &["X", "x"],
            ),
            ("g-pont-1", "g_pont_1", afa.g_pont_1.as_ref(), &["X", "x"]),
            ("g-pont-2", "g_pont_2", afa.g_pont_2.as_ref(), &["X", "x"]),
            ("i-pont", "i_pont", afa.i_pont.as_ref(), &["X", "x"]),
            ("j-pont", "j_pont", afa.j_pont.as_ref(), &["X", "x"]),
            ("j-pont-2", "j_pont_2", afa.j_pont_2.as_ref(), &["X", "x"]),
            ("k-pont-1", "k_pont_1", afa.k_pont_1.as_ref(), &["X", "x"]),
            ("k-pont-2", "k_pont_2", afa.k_pont_2.as_ref(), &["X", "x"]),
            ("m-pont-1", "m_pont_1", afa.m_pont_1.as_ref(), &["X", "x"]),
            ("m-pont-2", "m_pont_2", afa.m_pont_2.as_ref(), &["X", "x"]),
        ];
        let mut children = Vec::new();
        for (name, key, value, allowed) in points {
            self.opt_choice(
                &mut children,
                Ns::Afa,
                name,
                &at(pointer, key),
                value,
                allowed,
            );
        }
        Element::parent(Ns::Afa, "ÁfaNyilatkozat", children)
    }

    /// `ck:ÁltalánosAdatok`: every rovat a founding requires, in schema order.
    fn founding_altalanos(&mut self, adatok: &AltalanosAdatok) -> Element {
        let pointer = "/altalanos_adatok";
        let cegforma = Element::parent(
            Ns::R1,
            "Cégforma",
            vec![Element::text(Ns::R1, "CégformaMegnevezés", KFT_MEGNEVEZES)],
        )
        .with("rovat", "1")
        .with("fejléc", "A választott cégforma");
        let children = vec![
            cegforma,
            self.rovat(
                &at(pointer, "cegnev"),
                &adatok.cegnev,
                (Ns::R2, "Cégnév", "2", "A cég elnevezése"),
                Self::cegnev,
            ),
            self.rovat(
                &at(pointer, "ceg_szekhelye"),
                &adatok.ceg_szekhelye,
                (Ns::R5, "CégSzékhelye", "5", "A cég székhelye"),
                Self::szekhely,
            ),
            self.rovat(
                &at(pointer, "alapito_okirat_kelte"),
                &adatok.alapito_okirat_kelte,
                (Ns::R8, "AlapítóOkiratKelte", "8", "A létesítő okirat kelte"),
                Self::okirat_kelte,
            ),
            self.tevekenysegi_kor(
                &at(pointer, "ceg_tevekenysegi_kore"),
                &adatok.ceg_tevekenysegi_kore,
            ),
            self.rovat(
                &at(pointer, "jegyzett_toke"),
                &adatok.jegyzett_toke,
                (Ns::R11, "JegyzettTőke", "11", "A cég jegyzett tőkéje"),
                Self::jegyzett_toke,
            ),
            self.rovat(
                &at(pointer, "kepviseletre_jogosultak"),
                &adatok.kepviseletre_jogosultak,
                (
                    Ns::R13,
                    "KépviseletreJogosultak",
                    "13",
                    "A képviseletre jogosult(ak) adatai",
                ),
                Self::kepviselo,
            ),
            self.rovat(
                &at(pointer, "elektronikus_elerhetoseg"),
                &adatok.elektronikus_elerhetoseg,
                (
                    Ns::R45,
                    "ElektronikusElérhetőség",
                    "45",
                    "A cég elektronikus elérhetősége",
                ),
                Self::elerhetoseg,
            ),
        ];
        Element::parent(Ns::Ck, "ÁltalánosAdatok", children)
    }

    fn okirat_kelte(&mut self, pointer: &str, entry: &OkiratKelteAlrovat) -> Element {
        let datum = at(pointer, "okirat_datuma");
        if !rules::is_date(&entry.okirat_datuma) {
            self.findings.push(&datum, RuleCode::InvalidDate);
        }
        let children = vec![Element::text(
            Ns::R8,
            "OkiratDátuma",
            entry.okirat_datuma.as_str(),
        )];
        self.alrovat(Ns::R8, pointer, &entry.alrovat, children)
    }

    /// `r9:CégTevékenységiKöre`: `Alrovat1` for the main activity, then one
    /// `Alrovat` per further activity, each marked as not the main one.
    fn tevekenysegi_kor(&mut self, pointer: &str, kor: &TevekenysegiKor) -> Element {
        let main = self.tevekenyseg(
            &at(pointer, "fotevekenyseg"),
            &kor.fotevekenyseg,
            ("Alrovat1", "igen"),
        );
        let mut children = vec![main];
        let list = at(pointer, "tovabbi_tevekenysegek");
        if kor.tovabbi_tevekenysegek.len() > LIST_LIMIT {
            self.findings.push(&list, RuleCode::TooMany);
        }
        for (index, entry) in kor
            .tovabbi_tevekenysegek
            .iter()
            .take(LIST_LIMIT)
            .enumerate()
        {
            children.push(self.tevekenyseg(&at(&list, index), entry, ("Alrovat", "nem")));
        }
        Element::parent(Ns::R9, "CégTevékenységiKöre", children)
            .with("rovat", "9")
            .with("fejléc", "A cég tevékenysége")
    }

    fn tevekenyseg(
        &mut self,
        pointer: &str,
        entry: &Tevekenyseg,
        (name, fo): (&'static str, &'static str),
    ) -> Element {
        let teaor = at(pointer, "teaor25");
        if !teaor::is_teaor25(&entry.teaor25) {
            self.findings.push(&teaor, RuleCode::NotAllowed);
        }
        let children = vec![
            Element::text(Ns::Teaor, "TEÁOR25", entry.teaor25.as_str()),
            self.text(
                Ns::R9,
                "TevékenységiKörMegnevezés",
                &at(pointer, "megnevezes"),
                &entry.megnevezes,
                None,
            ),
            Element::text(Ns::R9, "Főtevékenység", fo),
        ];
        let mut element = self.alrovat(Ns::R9, pointer, &entry.alrovat, children);
        element.name = name;
        element
    }

    fn jegyzett_toke(&mut self, pointer: &str, entry: &JegyzettTokeAlrovat) -> Element {
        let mut children = vec![
            Element::text(Ns::R11, "Összeg", entry.osszeg.to_string()),
            self.pattern(
                Ns::Pn,
                "Pénznem",
                &at(pointer, "penznem"),
                &entry.penznem,
                rules::is_currency,
            ),
        ];
        self.opt_date(
            &mut children,
            Ns::Vi,
            "VáltozásIdőpontja",
            &at(pointer, "valtozas_idopontja"),
            entry.valtozas_idopontja.as_ref(),
        );
        self.alrovat(Ns::R11, pointer, &entry.alrovat, children)
    }

    fn elerhetoseg(&mut self, pointer: &str, entry: &ElerhetosegAlrovat) -> Element {
        let mut children = Vec::new();
        if let Some(honlap) = &entry.honlap {
            children.push(self.pattern(
                Ns::R45,
                "Honlap",
                &at(pointer, "honlap"),
                honlap,
                rules::is_web_address,
            ));
        }
        self.opt_choice(
            &mut children,
            Ns::R45,
            "KözvetlenKözleményAHonlapon",
            &at(pointer, "kozvetlen_kozlemeny_a_honlapon"),
            entry.kozvetlen_kozlemeny_a_honlapon.as_ref(),
            IGEN_NEM,
        );
        if let Some(cim) = &entry.elektronikus_kezbesitesi_cim {
            children.push(self.pattern(
                Ns::R45,
                "ElektronikusKézbesítésiCím",
                &at(pointer, "elektronikus_kezbesitesi_cim"),
                cim,
                rules::is_email,
            ));
        }
        if let Some(email) = &entry.e_mail {
            children.push(self.pattern(
                Ns::Email,
                "E-mail",
                &at(pointer, "e_mail"),
                email,
                rules::is_email,
            ));
        }
        self.opt_date(
            &mut children,
            Ns::Vi,
            "VáltozásIdőpontja",
            &at(pointer, "valtozas_idopontja"),
            entry.valtozas_idopontja.as_ref(),
        );
        self.alrovat(Ns::R45, pointer, &entry.alrovat, children)
    }

    /// Ptk. 3:161. §: each cash contribution is at least 100 000 Ft, and
    /// they add up to the single forint amount of rovat 11, which is at
    /// least 3 000 000 Ft. Other currencies are refused for now.
    fn capital(&mut self, members: &str, contributions: &[u64], toke: &[JegyzettTokeAlrovat]) {
        for (index, &amount) in contributions.iter().enumerate().take(LIST_LIMIT) {
            if amount < MIN_TORZSBETET {
                self.findings.push(
                    &at(&at(members, index), "torzsbetet"),
                    RuleCode::BelowStatutoryMinimum,
                );
            }
        }
        let pointer = "/altalanos_adatok/jegyzett_toke";
        let [entry] = toke else {
            if !toke.is_empty() {
                self.findings.push(pointer, RuleCode::SingleEntryExpected);
            }
            return;
        };
        if entry.penznem != "HUF" {
            self.findings
                .push(&at(&at(pointer, 0), "penznem"), RuleCode::NotAllowed);
            return;
        }
        if entry.osszeg < MIN_TORZSTOKE {
            self.findings.push(
                &at(&at(pointer, 0), "osszeg"),
                RuleCode::BelowStatutoryMinimum,
            );
        }
        let total: u128 = contributions.iter().map(|&amount| u128::from(amount)).sum();
        if !contributions.is_empty() && total != u128::from(entry.osszeg) {
            self.findings.push(members, RuleCode::CapitalMismatch);
        }
    }
}
