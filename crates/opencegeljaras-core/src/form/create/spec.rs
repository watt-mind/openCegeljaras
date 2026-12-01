//! The `form create` spec: a strict JSON shape for one change-registration
//! form.
//!
//! Key names are the XSD local element names with accents removed and camel
//! case turned into snake case. Unknown keys are refused at every level, so a
//! misspelt or unsupported element can never be silently dropped.

use serde::Deserialize;

/// The only accepted `spec_version`.
pub const SPEC_VERSION: u32 = 1;

/// One change-registration form request.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub spec_version: u32,
    pub form: String,
    pub cegforma: String,
    pub cegjegyzekszam: String,
    pub adatlap: Adatlap,
    pub altalanos_adatok: Option<AltalanosAdatok>,
    pub cegformatol_fuggo_adatok: Option<CegformatolFuggoAdatok>,
}

/// `vk:Adatlap`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adatlap {
    pub nev: String,
    pub tagolt_cim: TagoltCim,
    pub koltsegterites_osszeg: Option<u64>,
    pub illetek_osszeg: Option<u64>,
    pub eljaras_adatai: Option<EljarasAdatai>,
    pub mellekletek: Option<Mellekletek>,
    pub jogi_kepviselo_adatai: JogiKepviseloAdatai,
}

/// `vk:EljárásAdatai`; every flag is `igen` or `nem`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EljarasAdatai {
    pub nevfoglalasi_hatarozat: Option<String>,
    pub ismetelt_benyujtas: Option<String>,
    pub atalakulas_napja: Option<String>,
    pub rt_tozsdei_bevezetes_csak_tokeemeles: Option<String>,
    pub kft_jegyzett_toke: Option<String>,
    pub rt_tozsdei_bevezetes: Option<String>,
    pub rt_tozsdei_bevezetes_igazolasa: Option<String>,
    pub online_eljaras: Option<String>,
}

/// `melleklet:Mellékletek`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mellekletek {
    pub mellekletek_szama: Option<u64>,
    pub melleklet: Vec<Melleklet>,
}

/// `melleklet:Melléklet`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Melleklet {
    pub megnevezes: String,
    pub nyelv: Option<String>,
}

/// `jka:JogiKépviselőAdatai`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JogiKepviseloAdatai {
    pub nev: String,
    pub munkaltato_neve: Option<String>,
    pub tagolt_cim: TagoltCim,
    pub e_mail: String,
    pub telefon: Option<String>,
    pub kamarai_azonosito_szam: Option<String>,
}

/// `tc:TagoltCím`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagoltCim {
    pub orszag: Option<String>,
    pub irsz: Option<String>,
    pub hely: String,
    pub ker: Option<String>,
    pub terulet: Option<String>,
    pub jelleg: Option<String>,
    pub hsz: Option<String>,
    pub epulet: Option<String>,
    pub lepcsohaz: Option<String>,
    pub szint: Option<String>,
    pub ajto: Option<String>,
}

/// `vk:ÁltalánosAdatok`, the supported rovatok only.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AltalanosAdatok {
    pub cegnev: Option<Vec<CegnevAlrovat>>,
    pub ceg_szekhelye: Option<Vec<SzekhelyAlrovat>>,
    pub kepviseletre_jogosultak: Option<Vec<KepviseloAlrovat>>,
}

/// `vk:CégformátólFüggőAdatok`, the supported rovatok only.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CegformatolFuggoAdatok {
    pub kft_tagok_adatai: Option<Vec<KftTagAlrovat>>,
}

/// The `alrovat` attribute group shared by every rovat entry.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlrovatAttributes {
    pub sorszam: Option<u64>,
    pub aktualis_sorszam: Option<String>,
    pub torolve: Option<bool>,
    pub modositva: Option<bool>,
}

/// One `r2:Alrovat`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CegnevAlrovat {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub nev: String,
    pub kormanyhatarozat_szama: Option<String>,
    pub valtozas_idopontja: Option<String>,
}

/// One `r5:Alrovat`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SzekhelyAlrovat {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub tagolt_cim: TagoltCim,
    pub valtozas_idopontja: Option<String>,
}

/// One `r13:Alrovat`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KepviseloAlrovat {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub kepviselet_modja: String,
    pub meghatarozo_alairo: Option<String>,
    pub masik_alairo_neve: Option<String>,
    pub tisztseg: Title,
    pub termeszetes_szemely: TermeszetesSzemely,
    pub cegmutato: Option<Cegmutato>,
    pub cimpeldany_csatolva: Option<String>,
    pub jogviszony: Option<Jogviszony>,
    pub valtozas_idopontja: Option<String>,
}

/// One `r0109:Alrovat`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KftTagAlrovat {
    #[serde(default)]
    pub alrovat: AlrovatAttributes,
    pub szavazati_jog_merteke: Option<String>,
    pub termeszetes_szemely: Option<TermeszetesSzemely>,
    pub cegmutato: Option<Cegmutato>,
    pub kozos_kepviselo: Option<String>,
    pub jogviszony: Option<Jogviszony>,
    pub valtozas_idopontja: Option<String>,
    pub bizalmi_vagyonkezelo: Option<String>,
    pub egyeni_vallalkozoi_nyilvantartasi_szam: Option<String>,
}

/// `tisztseg:Tisztség`, an XSD choice of exactly one alternative.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Title {
    VezetoTisztsegviselo(String),
    Tisztsegviselo(String),
    Tisztseg(String),
}

/// `tsz:TermészetesSzemély` (`SzemélyesAdatokType`), `Személymutató` only.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TermeszetesSzemely {
    pub szemelymutato: Szemelymutato,
}

/// `szm:Személymutató`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Szemelymutato {
    pub nev: String,
    pub szuletesi_ido: Option<String>,
    pub anyja_neve: String,
    pub adoazonosito_jel: Option<String>,
    pub kulfoldi_adoazonosito_jel: Option<KulfoldiAdoazonosito>,
    pub nincs_adoazonosito_jel: Option<bool>,
    pub lakohely: Option<Lakohely>,
    pub kulfoldi_lakohely: Option<Lakohely>,
}

/// `szm:Lakóhely` and `szm:KülföldiLakóhely`, each one `TagoltCím`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lakohely {
    pub tagolt_cim: TagoltCim,
}

/// `szm:KülföldiAdóazonosítóJel` followed by `orszag:Ország`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KulfoldiAdoazonosito {
    pub azonosito: String,
    pub orszag: String,
}

/// `cm:Cégmutató`, `CégAzonosító` only.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cegmutato {
    pub ceg_azonosito: CegAzonosito,
}

/// `ca:CégAzonosító`, domestic identifiers only.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CegAzonosito {
    pub cegjegyzekszam: Option<String>,
    pub euid: Option<String>,
    pub nincs_euid: Option<bool>,
    pub nev: String,
    pub tagolt_cim: TagoltCim,
    pub adoszam: Option<String>,
}

/// `jv:Jogviszony`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jogviszony {
    pub kezdete: Option<String>,
    pub vege: Option<String>,
}
