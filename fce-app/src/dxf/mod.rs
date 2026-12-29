//! Exportação DXF (R2000, AC1015, em cm). `tests/dxf.rs` compara com a referência as entidades,
//! a ordem e os textos.
//!
//! Este arquivo tem a parte fixa, igual para todos os módulos: cabeçalho, tabelas, blocos, layouts e dicionários. O AutoCAD recusa
//! o arquivo sem a camada 0, os tipos ByLayer e ByBlock, o DIMSTYLE com código 105, os layouts ligados aos blocos e o $HANDSEED
//! acima do último identificador.
use fce_core::js::{jmax, jmin, jround, to_fixed};
use serde_json::Value;

pub mod fundacoes;
pub mod lajes;
pub mod pilares;
pub mod projeto;
pub mod vigas;

/// O DXF do resultado de um módulo, ou nada onde não há desenho. `r` e `ent` são o resultado e a entrada do motor
/// (em Estacas, `ent.aval` traz a avaliação da estaca); `prancha` põe a folha, e sem ela o desenho sai solto, em cm real.
pub fn gerar(modulo: &str, r: &Value, ent: &Value, prancha: bool) -> Option<String> {
    if r.is_null() || ent.is_null() { return None; }
    Some(match modulo {
        "vigas" => vigas::gerar(&fce_core::vigas::detalhe(ent), ent, prancha),
        "lajes" => lajes::gerar(r, ent, prancha),
        "pilares" => pilares::gerar(r, ent, prancha),
        "sapatas" => fundacoes::sapata(r, ent, prancha),
        "blocos" => fundacoes::bloco(r, ent, prancha),
        "estacas" => fundacoes::estaca(r, ent, &ent["aval"], prancha),
        "empuxo" if r["muro"].is_object() && !b(&r["muro"], "pendente") => fundacoes::muro(r, ent, prancha),
        _ => return None,
    })
}

/// Par `código, valor` do DXF.
pub type Par = (String, String);
/// Camada: nome, cor e tipo de linha (vazio é contínua).
pub type Camada = [String; 3];

pub(crate) fn n(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(f64::NAN) }
pub(crate) fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
pub(crate) fn b(v: &Value, k: &str) -> bool { v[k].as_bool().unwrap_or(false) }
pub(crate) fn l<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map_or(&[], |a| a) }
/// Número como o `String(x)` do JavaScript.
pub(crate) fn js(v: f64) -> String { if v == 0.0 { "0".into() } else { v.to_string() } }
pub(crate) fn inteiro(v: f64) -> String { js(jround(v)) }
/// Comprimento de texto como no JavaScript (unidades UTF-16).
pub(crate) fn tam(t: &str) -> f64 { t.encode_utf16().count() as f64 }
pub(crate) fn num(v: f64, c: usize) -> String { to_fixed(v, c).replace('.', ",") }
/// Uma casa, sem o ",0" do fim.
pub(crate) fn curto(v: f64) -> String { let t = num(v, 1); t.strip_suffix(",0").map_or(t.clone(), |x| x.into()) }
pub(crate) fn camada(nome: &str, cor: i32, tipo: &str) -> Camada { [nome.into(), cor.to_string(), tipo.into()] }

/// Letra fora do ASCII vira `\U+XXXX`, que todo leitor de DXF entende.
pub(crate) fn unicode(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.encode_utf16() { if (0x20..=0x7e).contains(&c) { o.push(c as u8 as char) } else { o.push_str(&format!("\\U+{c:04X}")) } }
    o
}

/// Limites do desenho.
#[derive(Debug, Clone, Copy)]
pub struct Caixa { pub x0: f64, pub y0: f64, pub x1: f64, pub y1: f64 }
impl Caixa {
    pub fn vazia() -> Caixa { Caixa { x0: f64::INFINITY, y0: f64::INFINITY, x1: f64::NEG_INFINITY, y1: f64::NEG_INFINITY } }
    pub fn ponto(&mut self, x: f64, y: f64) { self.x0 = jmin(self.x0, x); self.x1 = jmax(self.x1, x); self.y0 = jmin(self.y0, y); self.y1 = jmax(self.y1, y); }
}

/// Lista de pares, montada na ordem do arquivo.
#[derive(Default)]
pub struct Escrita(pub Vec<Par>);
impl Escrita {
    pub fn par(&mut self, c: i32, v: impl Into<String>) { self.0.push((c.to_string(), v.into())); }
    /// Pares escritos por extenso: `"0 SECTION|2 TABLES"`. Só para textos fixos.
    fn fixo(&mut self, t: &str) { for p in t.split('|') { let (c, v) = p.split_once(' ').unwrap_or((p, "")); self.0.push((c.into(), v.into())); } }
    /// Começo de uma entidade; o identificador e o dono são refeitos em `montar`.
    pub fn ent(&mut self, tipo: &str, cam: &str, classe: &str) {
        self.par(0, tipo); self.fixo("5 0|330 1F|100 AcDbEntity"); self.par(8, cam); self.par(100, classe);
    }
    pub fn linha(&mut self, cam: &str, x1: f64, y1: f64, x2: f64, y2: f64) {
        self.ent("LINE", cam, "AcDbLine");
        self.par(10, c3(x1)); self.par(20, c3(y1)); self.par(30, "0.0"); self.par(11, c3(x2)); self.par(21, c3(y2)); self.par(31, "0.0");
    }
    pub fn circulo(&mut self, cam: &str, x: f64, y: f64, r: f64) {
        self.ent("CIRCLE", cam, "AcDbCircle");
        self.par(10, c3(x)); self.par(20, c3(y)); self.par(30, "0.0"); self.par(40, c3(r));
    }
    /// MTEXT sem quebra automática; `\n` separa as linhas.
    pub fn texto(&mut self, cam: &str, x: f64, y: f64, h: f64, t: &str, al: i32) {
        self.ent("MTEXT", cam, "AcDbMText");
        self.par(10, c3(x)); self.par(20, c3(y)); self.par(30, "0.0"); self.par(40, c3(h)); self.par(41, "0.0"); self.par(71, al.to_string()); self.par(72, "1");
        self.par(1, t.split('\n').map(|q| unicode(&q.replace(['\\', '{', '}'], " "))).collect::<Vec<_>>().join("\\P")); self.par(7, "Standard");
    }
}
pub(crate) fn c3(v: f64) -> String { to_fixed(v, 3) }

/// Tipos de linha que o programa define: nome, descrição e traço.
type TipoLinha = (String, String, Vec<f64>);
fn tipo_conhecido(k: &str) -> (&'static str, Vec<f64>) {
    match k { "DASHED" => ("Dashed __ __ __", vec![1.0, -0.5]), "CENTER" => ("Center ____ _ ____ _", vec![1.25, -0.25, 0.25, -0.25]), _ => ("", vec![]) }
}

/// Limites pelos pontos das entidades, para quem não informa a folha.
fn limites(ents: &[Par]) -> Caixa {
    let mut q = Caixa::vazia();
    for (c, v) in ents {
        let v = v.parse().unwrap_or(f64::NAN);
        match c.as_str() { "10" | "11" => { q.x0 = jmin(q.x0, v); q.x1 = jmax(q.x1, v); } "20" | "21" => { q.y0 = jmin(q.y0, v); q.y1 = jmax(q.y1, v); } _ => {} }
    }
    if q.x0.is_finite() && q.y0.is_finite() { q } else { Caixa { x0: 0.0, y0: 0.0, x1: 100.0, y1: 100.0 } }
}

/// O que cada desenho entrega para virar arquivo.
#[derive(Default)]
pub struct Arquivo<'a> {
    pub camadas: &'a [Camada],
    pub ents: &'a [Par],
    pub ext: Option<Caixa>,
    pub ltscale: Option<&'a str>,
    /// Definições de tipo de linha lidas de outro DXF.
    pub tipos: &'a [Vec<Par>],
}

pub fn montar(a: &Arquivo) -> String {
    let e = a.ext.unwrap_or_else(|| limites(a.ents));
    let mut seq = 0x100u32;
    let mut id = || { let h = format!("{seq:X}"); seq += 1; h };
    let mut camadas = vec![camada("0", 7, "Continuous")];
    for c in a.camadas {
        if camadas.iter().any(|x| x[0] == c[0]) { continue; }
        camadas.push([c[0].clone(), c[1].clone(), if c[2].is_empty() { "Continuous".into() } else { c[2].clone() }]);
    }
    let mut tipos: Vec<TipoLinha> = vec![];
    let tem = |tipos: &[TipoLinha], k: &str| ["BYLAYER", "BYBLOCK", "CONTINUOUS"].contains(&k) || tipos.iter().any(|t| t.0.to_uppercase() == k);
    for t in a.tipos {
        let q = |c: &str| t.iter().find(|x| x.0 == c).map_or(String::new(), |x| x.1.clone());
        let nome = q("2");
        if !tem(&tipos, &nome.to_uppercase()) { tipos.push((nome, q("3"), t.iter().filter(|x| x.0 == "49").map(|x| x.1.parse().unwrap_or(f64::NAN)).collect())); }
    }
    for c in &camadas {
        let k = c[2].to_uppercase();
        if !tem(&tipos, &k) { let (d, t) = tipo_conhecido(&k); tipos.push((c[2].clone(), d.into(), t)); }
    }

    fn tabela(o: &mut Escrita, nome: &str, h: &str, q: usize) { o.fixo("0 TABLE"); o.par(2, nome); o.par(5, h); o.fixo("330 0|100 AcDbSymbolTable"); o.par(70, q.to_string()); }
    fn reg(o: &mut Escrita, nome: &str, h: String, dono: &str, classe: &str) { o.par(0, nome); o.par(if nome == "DIMSTYLE" { 105 } else { 5 }, h); o.par(330, dono); o.fixo("100 AcDbSymbolTableRecord"); o.par(100, classe); }
    fn dic(o: &mut Escrita, h: &str, dono: &str, itens: &[(&str, &str)]) {
        o.fixo("0 DICTIONARY"); o.par(5, h); o.par(330, dono); o.fixo("100 AcDbDictionary|281 1");
        for (nome, x) in itens { o.par(3, *nome); o.par(350, *x); }
    }

    let mut o = Escrita::default();
    o.fixo("0 SECTION|2 CLASSES");
    for (x, y) in [("ACDBDICTIONARYWDFLT", "AcDbDictionaryWithDefault"), ("ACDBPLACEHOLDER", "AcDbPlaceHolder"), ("LAYOUT", "AcDbLayout")] {
        o.fixo("0 CLASS"); o.par(1, x); o.par(2, y); o.fixo("3 ObjectDBX Classes|90 0|280 0|281 0");
    }
    o.fixo("0 ENDSEC|0 SECTION|2 TABLES");
    let (larg, alt) = (jmax(e.x1 - e.x0, 1.0), jmax(e.y1 - e.y0, 1.0));
    tabela(&mut o, "VPORT", "8", 1); reg(&mut o, "VPORT", "23".into(), "8", "AcDbViewportTableRecord");
    o.fixo("2 *Active|70 0|10 0.0|20 0.0|11 1.0|21 1.0"); o.par(12, c3((e.x0 + e.x1) / 2.0)); o.par(22, c3((e.y0 + e.y1) / 2.0));
    o.fixo("13 0.0|23 0.0|14 10.0|24 10.0|15 10.0|25 10.0|16 0.0|26 0.0|36 1.0|17 0.0|27 0.0|37 0.0"); o.par(40, c3(1.1 * jmax(alt, larg / 1.6)));
    o.fixo("41 1.6|42 50.0|43 0.0|44 0.0|50 0.0|51 0.0|71 0|72 1000|73 1|74 3|75 0|76 0|77 0|78 0|281 0|65 0|146 0.0|0 ENDTAB");
    tabela(&mut o, "LTYPE", "2", tipos.len() + 3);
    let base = [("ByBlock".to_string(), String::new(), vec![]), ("ByLayer".to_string(), String::new(), vec![]), ("Continuous".to_string(), "Solid line".to_string(), vec![])];
    for (nome, desc, traco) in base.iter().chain(&tipos) {
        reg(&mut o, "LTYPE", id(), "2", "AcDbLinetypeTableRecord");
        o.par(2, nome.as_str()); o.fixo("70 0"); o.par(3, desc.as_str()); o.fixo("72 65"); o.par(73, traco.len().to_string()); o.par(40, c3(traco.iter().map(|x| x.abs()).sum()));
        for x in traco { o.par(49, js(*x)); o.fixo("74 0"); }
    }
    o.fixo("0 ENDTAB");
    tabela(&mut o, "LAYER", "1", camadas.len());
    for c in &camadas { reg(&mut o, "LAYER", id(), "1", "AcDbLayerTableRecord"); o.par(2, c[0].as_str()); o.fixo("70 0"); o.par(62, c[1].as_str()); o.par(6, c[2].as_str()); o.fixo("370 -3|390 13"); }
    o.fixo("0 ENDTAB");
    tabela(&mut o, "STYLE", "5", 1); reg(&mut o, "STYLE", "29".into(), "5", "AcDbTextStyleTableRecord"); o.fixo("2 Standard|70 0|40 0.0|41 1.0|50 0.0|71 0|42 2.5|3 txt|4 |0 ENDTAB");
    tabela(&mut o, "VIEW", "7", 0); o.fixo("0 ENDTAB"); tabela(&mut o, "UCS", "6", 0); o.fixo("0 ENDTAB");
    tabela(&mut o, "APPID", "3", 1); reg(&mut o, "APPID", "2A".into(), "3", "AcDbRegAppTableRecord"); o.fixo("2 ACAD|70 0|0 ENDTAB");
    tabela(&mut o, "DIMSTYLE", "4", 1); o.fixo("100 AcDbDimStyleTable"); reg(&mut o, "DIMSTYLE", "2B".into(), "4", "AcDbDimStyleTableRecord"); o.fixo("2 Standard|70 0|0 ENDTAB");
    let blocos = [["*Model_Space", "1F", "18", "19", "1A", "Model"], ["*Paper_Space", "1B", "1C", "1D", "1E", "Layout1"]];
    tabela(&mut o, "BLOCK_RECORD", "9", 2);
    for x in blocos { reg(&mut o, "BLOCK_RECORD", x[1].into(), "9", "AcDbBlockTableRecord"); o.par(2, x[0]); o.par(340, x[4]); }
    o.fixo("0 ENDTAB|0 ENDSEC|0 SECTION|2 BLOCKS");
    for x in blocos {
        o.fixo("0 BLOCK"); o.par(5, x[2]); o.par(330, x[1]); o.fixo("100 AcDbEntity|8 0|100 AcDbBlockBegin"); o.par(2, x[0]); o.fixo("70 0|10 0.0|20 0.0|30 0.0"); o.par(3, x[0]); o.par(1, "");
        o.fixo("0 ENDBLK"); o.par(5, x[3]); o.par(330, x[1]); o.fixo("100 AcDbEntity|8 0|100 AcDbBlockEnd");
    }
    o.fixo("0 ENDSEC|0 SECTION|2 ENTITIES");
    for (c, v) in a.ents { o.0.push((c.clone(), match c.as_str() { "5" => id(), "330" => "1F".into(), _ => v.clone() })); }
    o.fixo("0 ENDSEC|0 SECTION|2 OBJECTS");
    dic(&mut o, "A", "0", &[("ACAD_GROUP", "C"), ("ACAD_LAYOUT", "D"), ("ACAD_MLINESTYLE", "10"), ("ACAD_PLOTSETTINGS", "11"), ("ACAD_PLOTSTYLENAME", "12")]);
    dic(&mut o, "C", "A", &[]); dic(&mut o, "D", "A", &blocos.map(|x| (x[5], x[4]))); dic(&mut o, "10", "A", &[("Standard", "22")]); dic(&mut o, "11", "A", &[]);
    o.fixo("0 ACDBDICTIONARYWDFLT|5 12|330 A|100 AcDbDictionary|281 1|3 Normal|350 13|100 AcDbDictionaryWithDefault|340 13|0 ACDBPLACEHOLDER|5 13|330 12");
    for (k, x) in blocos.iter().enumerate() {
        o.fixo("0 LAYOUT"); o.par(5, x[4]);
        o.fixo("330 D|100 AcDbPlotSettings|1 |4 A3|6 |40 7.5|41 20.0|42 7.5|43 20.0|44 420.0|45 297.0|46 0.0|47 0.0|48 0.0|49 0.0|140 0.0|141 0.0|142 1.0|143 1.0");
        o.par(70, if k == 0 { "1024" } else { "0" });
        o.fixo("72 1|73 0|74 5|7 |75 16|147 1.0|148 0.0|149 0.0|100 AcDbLayout"); o.par(1, x[5]); o.fixo("70 1"); o.par(71, k.to_string());
        o.fixo("10 0.0|20 0.0|11 420.0|21 297.0|12 0.0|22 0.0|32 0.0|14 1e+20|24 1e+20|34 1e+20|15 -1e+20|25 -1e+20|35 -1e+20|146 0.0|13 0.0|23 0.0|33 0.0|16 1.0|26 0.0|36 0.0|17 0.0|27 1.0|37 0.0|76 1");
        o.par(330, x[1]);
    }
    o.fixo("0 MLINESTYLE|5 22|102 {ACAD_REACTORS|330 10|102 }|330 10|100 AcDbMlineStyle|2 Standard|70 0|3 |62 256|51 90.0|52 90.0|71 2|49 0.5|62 256|6 BYLAYER|49 -0.5|62 256|6 BYLAYER|0 ENDSEC|0 EOF");

    // o cabeçalho depende de quantos identificadores saíram
    let mut h = Escrita::default();
    h.fixo("0 SECTION|2 HEADER|9 $ACADVER|1 AC1015|9 $DWGCODEPAGE|3 ANSI_1252|9 $EXTMIN"); h.par(10, c3(e.x0)); h.par(20, c3(e.y0)); h.fixo("30 0.0|9 $EXTMAX"); h.par(10, c3(e.x1)); h.par(20, c3(e.y1));
    h.fixo("30 0.0|9 $LTSCALE"); h.par(40, a.ltscale.unwrap_or("1.0")); h.fixo("9 $INSUNITS|70 5|9 $MEASUREMENT|70 1|9 $HANDSEED"); h.par(5, id()); h.fixo("0 ENDSEC");
    let mut t = String::new();
    for (c, v) in h.0.iter().chain(&o.0) { t.push_str(c); t.push_str("\r\n"); t.push_str(v); t.push_str("\r\n"); }
    t
}
