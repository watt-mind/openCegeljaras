//! The `form create` spec for a registration request (cégbejegyzési
//! kérelem): the same conventions as the change-registration spec, with the
//! rovatok a founding requires.
//!
//! Types shared with the change-registration spec (addresses, attorney,
//! attachments, representatives, persons) are reused unchanged, so a value
//! is spelt the same way in both forms.

use serde::Deserialize;

use super::super::spec::{
    AlrovatAttributes, Cegmutato, CegnevAlrovat, JogiKepviseloAdatai, Jogviszony, KepviseloAlrovat,
    KftTagAlrovat, Mellekletek, SzekhelyAlrovat, TagoltCim, TermeszetesSzemely,
};

/// One registration request.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundingSpec {
    pub spec_version: u32,
    pub form: String,
    pub cegforma: String,
    pub adatlap: Adatlap,
    pub altalanos_adatok: AltalanosAdatok,
    pub cegformatol_fuggo_adatok: CegformatolFuggoAdatok,
}

/// `ck:Adatlap`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adatlap {
    pub kerelmezo_adatai: KerelmezoAdatai,
    pub koltsegterites_osszeg: Option<u64>,
    pub illetek_osszeg: Option<u64>,
    pub eljaras_adatai: Option<EljarasAdatai>,
    pub mellekletek: Option<Mellekletek>,
    pub afa_nyilatkozat: AfaNyilatkozat,
    pub jogi_kepviselo_adatai: JogiKepviseloAdatai,
}

/// `ck:KérelmezőAdatai`: the name and seat of the company being founded.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KerelmezoAdatai {
    pub nev: String,
    pub tagolt_cim: TagoltCim,
}

/// `ck:EljárásAdatai`; flags are `igen` or `nem`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EljarasAdatai {
    pub nevfoglalasi_hatarozat: Option<String>,
    pub szerzodesminta: Option<String>,
    pub cegjegyzekszam: Option<String>,
    pub atalakulas_napja: Option<String>,
    pub online_eljaras: Option<String>,
}

/// `afa:ÁfaNyilatkozat`. Every point is optional and written as the string
/// the schema enumerates (`"1"`, `"G"`, `"X"`, …). The keys are the element
/// names with `-` turned into `_` and lower case
/// (`b-pont-G` → `b_pont_g`).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AfaNyilatkozat {
    pub a_pont: Option<String>,
    pub b_pont_1: Option<String>,
    pub b_pont_g: Option<String>,
    pub b_pont_h: Option<String>,
    pub b_pont_i: Option<String>,
    pub b_pont_j: Option<String>,
    pub b_pont_k: Option<String>,
    pub b_pont_l: Option<String>,
    pub b_pont_m: Option<String>,
    pub b_pont_r: Option<String>,
    pub b_pont_n: Option<String>,
    pub b_pont_s: Option<String>,
    pub b_pont_t: Option<String>,
    pub b_pont_v: Option<String>,
    pub b_pont_p: Option<String>,
    pub c_pont_6: Option<String>,
    pub c_pont_2: Option<String>,
    pub c_pont_7: Option<String>,
    pub c_pont_8: Option<String>,
    pub c_pont_5: Option<String>,
    pub e_pont_1: Option<String>,
    pub e_pont_8: Option<String>,
    pub e_pont_9: Option<String>,
    pub e_pont_7: Option<String>,
    pub f_pont_penzforgalom: Option<String>,
    pub g_pont_1: Option<String>,
    pub g_pont_2: Option<String>,
    pub i_pont: Option<String>,
    pub j_pont: Option<String>,
    pub j_pont_2: Option<String>,
    pub k_pont_1: Option<String>,
    pub k_pont_2: Option<String>,
    pub m_pont_1: Option<String>,
    pub m_pont_2: Option<String>,
}

/// `ck:ÁltalánosAdatok`: the rovatok a founding must carry. Rovat 1 is
/// derived from `cegforma` and is not part of the spec.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AltalanosAdatok {
    pub cegnev: Vec<CegnevAlrovat>,
    pub ceg_szekhelye: Vec<SzekhelyAlrovat>,
    pub alapito_okirat_kelte: Vec<OkiratKelteAlrovat>,
    pub ceg_tevekenysegi_kore: TevekenysegiKor,
    pub jegyzett_toke: Vec<JegyzettTokeAlrovat>,
    pub kepviseletre_jogosultak: Vec<KepviseloAlrovat>,
    pub elektronikus_elerhetoseg: Vec<ElerhetosegAlrovat>,
}

/// One `r8:Alrovat`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OkiratKelteAlrovat {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub okirat_datuma: String,
}

/// `r9:CégTevékenységiKöre`: `Alrovat1` is the main activity, every
/// further `Alrovat` another one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TevekenysegiKor {
    pub fotevekenyseg: Tevekenyseg,
    #[serde(default)]
    pub tovabbi_tevekenysegek: Vec<Tevekenyseg>,
}

/// One activity: a TEÁOR'25 code and its name.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tevekenyseg {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub teaor25: String,
    pub megnevezes: String,
}

/// One `r11:Alrovat`. The amount is a whole number of `penznem` units.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JegyzettTokeAlrovat {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub osszeg: u64,
    pub penznem: String,
    pub valtozas_idopontja: Option<String>,
}

/// One `r45:Alrovat`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElerhetosegAlrovat {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub honlap: Option<String>,
    pub kozvetlen_kozlemeny_a_honlapon: Option<String>,
    pub elektronikus_kezbesitesi_cim: Option<String>,
    pub e_mail: Option<String>,
    pub valtozas_idopontja: Option<String>,
}

/// `ck:CégformátólFüggőAdatok` for a Kft.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CegformatolFuggoAdatok {
    pub kft_tagok_adatai: Vec<AlapitoKftTag>,
}

/// One founding member: an `r0109:Alrovat` plus the member's cash
/// contribution (`torzsbetet`, in forints). The form has no element for the
/// contribution; it is checked against rovat 11 and the Ptk. minimums, then
/// left to the deed of foundation.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlapitoKftTag {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub torzsbetet: u64,
    pub szavazati_jog_merteke: Option<String>,
    pub termeszetes_szemely: Option<TermeszetesSzemely>,
    pub cegmutato: Option<Cegmutato>,
    pub kozos_kepviselo: Option<String>,
    pub jogviszony: Option<Jogviszony>,
    pub valtozas_idopontja: Option<String>,
    pub bizalmi_vagyonkezelo: Option<String>,
    pub egyeni_vallalkozoi_nyilvantartasi_szam: Option<String>,
}

impl AlapitoKftTag {
    /// Split into the contribution and the rovat entry it serialises as.
    #[must_use]
    pub fn into_parts(self) -> (u64, KftTagAlrovat) {
        (
            self.torzsbetet,
            KftTagAlrovat {
                alrovat: self.alrovat,
                szavazati_jog_merteke: self.szavazati_jog_merteke,
                termeszetes_szemely: self.termeszetes_szemely,
                cegmutato: self.cegmutato,
                kozos_kepviselo: self.kozos_kepviselo,
                jogviszony: self.jogviszony,
                valtozas_idopontja: self.valtozas_idopontja,
                bizalmi_vagyonkezelo: self.bizalmi_vagyonkezelo,
                egyeni_vallalkozoi_nyilvantartasi_szam: self.egyeni_vallalkozoi_nyilvantartasi_szam,
            },
        )
    }
}
