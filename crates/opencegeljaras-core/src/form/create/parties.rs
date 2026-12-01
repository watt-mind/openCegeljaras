//! Builders for people, companies, titles, and legal relationships, shared
//! by rovat 13 and rovat 1(09).

use super::build::{Builder, at};
use super::rules::{self, RuleCode};
use super::spec::{CegAzonosito, Cegmutato, Jogviszony, Szemelymutato, TermeszetesSzemely, Title};
use super::xml::{Element, Ns};

impl Builder {
    pub(super) fn tisztseg(&mut self, pointer: &str, tisztseg: &Title) -> Element {
        let child = match tisztseg {
            Title::VezetoTisztsegviselo(value) => self.title(
                Ns::Tisztseg,
                "VezetőTisztségviselő",
                &at(pointer, "vezeto_tisztsegviselo"),
                value,
                rules::VEZETO_TISZTSEGVISELO,
            ),
            Title::Tisztsegviselo(value) => self.title(
                Ns::Tisztseg,
                "Tisztségviselő",
                &at(pointer, "tisztsegviselo"),
                value,
                rules::TISZTSEGVISELO,
            ),
            Title::Tisztseg(value) => self.text(
                Ns::Tisztseg,
                "Tisztség",
                &at(pointer, "tisztseg"),
                value,
                None,
            ),
        };
        Element::parent(Ns::Tisztseg, "Tisztség", vec![child])
    }

    /// A title restricted by `cjszoveg`, `maxLength` 64, and its pattern.
    fn title(
        &mut self,
        ns: Ns,
        name: &'static str,
        pointer: &str,
        value: &str,
        titles: &[&str],
    ) -> Element {
        if !rules::is_title(value, titles) {
            self.findings.push(pointer, RuleCode::NotAllowed);
        }
        self.text(ns, name, pointer, value, Some(64))
    }

    pub(super) fn termeszetes_szemely(
        &mut self,
        pointer: &str,
        szemely: &TermeszetesSzemely,
    ) -> Element {
        let mutato = self.szemelymutato(&at(pointer, "szemelymutato"), &szemely.szemelymutato);
        Element::parent(Ns::Tsz, "TermészetesSzemély", vec![mutato])
    }

    fn szemelymutato(&mut self, pointer: &str, mutato: &Szemelymutato) -> Element {
        let mut children = vec![self.text(Ns::Nev, "Név", &at(pointer, "nev"), &mutato.nev, None)];
        self.opt_date(
            &mut children,
            Ns::Szm,
            "SzületésiIdő",
            &at(pointer, "szuletesi_ido"),
            mutato.szuletesi_ido.as_ref(),
        );
        children.push(self.text(
            Ns::Anev,
            "AnyjaNeve",
            &at(pointer, "anyja_neve"),
            &mutato.anyja_neve,
            None,
        ));
        let alternatives = usize::from(mutato.adoazonosito_jel.is_some())
            + usize::from(mutato.kulfoldi_adoazonosito_jel.is_some())
            + usize::from(mutato.nincs_adoazonosito_jel.is_some());
        if alternatives > 1 {
            self.findings.push(pointer, RuleCode::ChoiceConflict);
        }
        if let Some(jel) = &mutato.adoazonosito_jel {
            children.push(self.pattern(
                Ns::Aj,
                "AdóazonosítóJel",
                &at(pointer, "adoazonosito_jel"),
                jel,
                rules::is_adoazonosito_jel,
            ));
        }
        if let Some(kulfoldi) = &mutato.kulfoldi_adoazonosito_jel {
            let base = at(pointer, "kulfoldi_adoazonosito_jel");
            children.push(self.text(
                Ns::Szm,
                "KülföldiAdóazonosítóJel",
                &at(&base, "azonosito"),
                &kulfoldi.azonosito,
                Some(40),
            ));
            children.push(self.pattern(
                Ns::Orszag,
                "Ország",
                &at(&base, "orszag"),
                &kulfoldi.orszag,
                rules::is_country,
            ));
        }
        if let Some(nincs) = mutato.nincs_adoazonosito_jel {
            if !nincs {
                self.findings
                    .push(&at(pointer, "nincs_adoazonosito_jel"), RuleCode::MustBeTrue);
            }
            children.push(Element::text(Ns::Naj, "NincsAdóazonosítóJel", "true"));
        }
        for (name, key, cim) in [
            ("Lakóhely", "lakohely", mutato.lakohely.as_ref()),
            (
                "KülföldiLakóhely",
                "kulfoldi_lakohely",
                mutato.kulfoldi_lakohely.as_ref(),
            ),
        ] {
            if let Some(cim) = cim {
                let address =
                    self.tagolt_cim(&at(&at(pointer, key), "tagolt_cim"), &cim.tagolt_cim);
                children.push(Element::parent(Ns::Szm, name, vec![address]));
            }
        }
        Element::parent(Ns::Szm, "Személymutató", children)
    }

    pub(super) fn cegmutato(&mut self, pointer: &str, cegmutato: &Cegmutato) -> Element {
        let azonosito = self.ceg_azonosito(&at(pointer, "ceg_azonosito"), &cegmutato.ceg_azonosito);
        Element::parent(Ns::Cm, "Cégmutató", vec![azonosito])
    }

    fn ceg_azonosito(&mut self, pointer: &str, ceg: &CegAzonosito) -> Element {
        let mut children = Vec::new();
        if let Some(szam) = &ceg.cegjegyzekszam {
            children.push(self.pattern(
                Ns::Cgjsz,
                "Cégjegyzékszám",
                &at(pointer, "cegjegyzekszam"),
                szam,
                rules::is_cegjegyzekszam,
            ));
        }
        match (&ceg.euid, ceg.nincs_euid) {
            (Some(euid), None) => children.push(self.pattern(
                Ns::Euid,
                "EUID",
                &at(pointer, "euid"),
                euid,
                rules::is_euid,
            )),
            (None, Some(nincs)) => {
                if !nincs {
                    self.findings
                        .push(&at(pointer, "nincs_euid"), RuleCode::MustBeTrue);
                }
                children.push(Element::text(Ns::Euid, "NincsEUID", "true"));
            }
            (Some(_), Some(_)) => self.findings.push(pointer, RuleCode::ChoiceConflict),
            (None, None) => self.findings.push(pointer, RuleCode::ChoiceMissing),
        }
        children.push(self.text(Ns::Nev, "Név", &at(pointer, "nev"), &ceg.nev, None));
        children.push(self.tagolt_cim(&at(pointer, "tagolt_cim"), &ceg.tagolt_cim));
        if let Some(adoszam) = &ceg.adoszam {
            children.push(self.pattern(
                Ns::Ca,
                "Adószám",
                &at(pointer, "adoszam"),
                adoszam,
                rules::is_adoszam,
            ));
        }
        Element::parent(Ns::Ca, "CégAzonosító", children)
    }

    pub(super) fn jogviszony(&mut self, pointer: &str, jogviszony: &Jogviszony) -> Element {
        let mut children = Vec::new();
        self.opt_date(
            &mut children,
            Ns::Jv,
            "Kezdete",
            &at(pointer, "kezdete"),
            jogviszony.kezdete.as_ref(),
        );
        self.opt_date(
            &mut children,
            Ns::Jv,
            "Vége",
            &at(pointer, "vege"),
            jogviszony.vege.as_ref(),
        );
        Element::parent(Ns::Jv, "Jogviszony", children)
    }
}
