//! Ninguém digita só dados bons: campo vazio, zero, negativo, letra, valor enorme, linhas a mais e a menos. Nada disso pode travar o
//! programa, nem deixar "NaN" ou "inf" na tela, na memória, no DXF ou na vista 3D. O sorteio é fixo: o mesmo erro aparece sempre.
//! `FCE_SORTEIOS=5000` procura mais fundo.
use fce_app::cena3d::{camadas, desenhar, Camera, Pedido};
use fce_app::formulario::{Tipo, Valores};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

struct Sorte(u64);
impl Sorte {
    fn n(&mut self, k: usize) -> usize {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 % k.max(1) as u64) as usize
    }
}

fn valor(s: &mut Sorte, atual: &str) -> String {
    let v = fce_app::unid::parse_br(atual);
    match s.n(16) {
        0 => String::new(), 1 => "0".into(), 2 => "-1".into(), 3 => "abc".into(), 4 => "1000000".into(), 5 => "0,001".into(), 6 => "1".into(), 7 => "x".into(),
        k => { let f = [0.1, 0.3, 0.5, 0.8, 1.3, 2.0, 5.0, 20.0][k - 8]; if v.is_finite() { format!("{:.3}", v * f).replace('.', ",") } else { format!("{}", 10.0 * f).replace('.', ",") } }
    }
}

/// "NaN", "inf" ou "undefined" soltos no texto ("fctk,inf" e "Borda inf." são abreviações), ou um erro cru do leitor de dados.
fn sujo(t: &str) -> Option<String> {
    let t = t.replace(",inf", "").replace("inf.", "");
    let ruim = |l: &str| l.split(|c: char| !c.is_alphanumeric()).any(|p| matches!(p, "NaN" | "inf" | "undefined" | "null")) || l.contains('∞') || l.contains("invalid type") || l.contains("falha interna");
    t.split(['\n', '<']).find(|l| ruim(l)).map(|l| l.chars().take(160).collect())
}

fn sortear(id: &str) {
    let n: usize = std::env::var("FCE_SORTEIOS").ok().and_then(|x| x.parse().ok()).unwrap_or(150);
    let m = fce_app::modulos::por_id(id).unwrap();
    let f = m.formulario(false);
    let mut s = Sorte(0x9E37_79B9_7F4A_7C15 ^ id.bytes().fold(7, |a, b| a * 31 + b as u64));
    let campos: Vec<_> = f.campos().collect();
    let mut ruins: Vec<String> = Vec::new();
    let mut vistos = std::collections::BTreeSet::new();
    let (mut aceitos, mut pior) = (0, 0.0_f64);
    for _ in 0..n {
        let mut v = Valores::novo(&f, false);
        let mut hist = String::new();
        for _ in 0..1 + s.n(5) {
            let c = campos[s.n(campos.len())];
            match &c.tipo {
                Tipo::Num { .. } => { let t = valor(&mut s, v.txt(&c.id)); hist += &format!(" {}={t:?}", c.id); v.definir(&c.id, &t); }
                Tipo::Lista(o) | Tipo::Alterna(o) | Tipo::Escolha(o) => if !o.is_empty() { let t = o[s.n(o.len())].valor.clone(); hist += &format!(" {}={t:?}", c.id); v.definir(&c.id, &t); },
                Tipo::Marca => { let t = if v.marcado(&c.id) { "0" } else { "1" }; hist += &format!(" {}={t}", c.id); v.definir(&c.id, t); }
                Tipo::Grade(g) => {
                    match s.n(4) {
                        0 => for _ in 0..1 + s.n(4) { v.add_linha(&c.id); },
                        1 => { let l = v.linhas(&c.id); v.tirar_linha(&c.id, s.n(l)); }
                        _ => {}
                    }
                    for _ in 0..1 + s.n(4) {
                        if v.linhas(&c.id) == 0 { break; }
                        let (r, k) = (s.n(v.linhas(&c.id)), s.n(g.colunas.len()));
                        let t = match &g.colunas[k].lista { Some(o) => o[s.n(o.len())].valor.clone(), None => valor(&mut s, v.cel(&c.id, r, k)) };
                        v.def_cel(&c.id, r, k, &t);
                    }
                    hist += &format!(" {}={:?}", c.id, v.grade(&c.id));
                }
                _ => {}
            }
        }
        if std::env::var("FCE_SORTEIOS_VER").is_ok() { eprintln!("{id}:{hist}"); }
        let t0 = Instant::now();
        let achado = catch_unwind(AssertUnwindSafe(|| {
            let r = fce_app::modulos::calcular(m.as_ref(), &v);
            let mut ach = Vec::new();
            for kgf in [false, true] {
                if let Some(l) = sujo(&fce_app::doc::texto_simples(&r.blocos, kgf)) { ach.push(format!("tela: {l}")); }
                if let Some(l) = sujo(&r.memoria_em(kgf)) { ach.push(format!("memória: {l}")); }
            }
            if let Some(l) = sujo(&fce_app::doc::montar(&r.blocos, 900.0, false).0) { ach.push(format!("folha: {l}")); }
            if !r.recusado {
                let id = match id { "viga" => "vigas", "laj" => "lajes", "pil" => "pilares", "sap" => "sapatas", "blo" => "blocos", "est" => "estacas", "emp" => "empuxo", x => x };
                if let Some(d) = fce_app::dxf::gerar(id, &r.json, &r.entrada, false) { if let Some(l) = sujo(&d) { ach.push(format!("DXF: {l}")); } }
                if !camadas(id).is_empty() {
                    let d = desenhar(id, &r.json, &r.entrada, &Pedido { cam: Camera::vista(id, "iso"), larg: 900.0, alt: 600.0, kgf: false, sem: &[], mapa: "off", medir: &|t| t.len() as f64 * 6.0 });
                    if format!("{:?}", d.tracos).contains("NaN") { ach.push("3D: NaN".into()); }
                }
            }
            (r.recusado, ach)
        }));
        pior = pior.max(t0.elapsed().as_secs_f64());
        match achado {
            Err(_) => ruins.push(format!("TRAVOU com{hist}")),
            Ok((rec, ach)) => { if !rec { aceitos += 1; } for a in ach { if vistos.insert(a.chars().filter(|c| !c.is_ascii_digit()).take(60).collect::<String>()) { ruins.push(format!("{a}\n      com{hist}")); } } }
        }
    }
    println!("{id}: {aceitos} de {n} aceitos; o mais lento levou {:.0} ms", pior * 1000.0);
    assert!(ruins.is_empty(), "{id}: {} problemas\n  {}", ruins.len(), ruins.iter().take(12).cloned().collect::<Vec<_>>().join("\n  "));
    assert!(aceitos * 5 > n, "{id}: o sorteio quase não passa da entrada ({aceitos} de {n})");
}

macro_rules! casos { ($($t:ident $id:literal),* $(,)?) => { $(#[test] fn $t() { sortear($id); })* } }
casos! { viga "viga", flexao "flex", composta "fc", cisalhamento "cis", flecha "fl", continua "cont", lajes "laj", flecha_laje "lfl",
    puncao "pun", pilares "pil", sapatas "sap", blocos "blo", estacas "est", empuxo "emp" }

#[test]
fn a_recusa_diz_qual_campo() {
    let com = |id: &str, mexer: &dyn Fn(&mut Valores)| {
        let m = fce_app::modulos::por_id(id).unwrap();
        let mut v = Valores::novo(&m.formulario(false), false);
        mexer(&mut v);
        let r = fce_app::modulos::calcular(m.as_ref(), &v);
        (r.recusado, fce_app::doc::texto_simples(&r.blocos, false))
    };
    let tem = |x: (bool, String), t: &str| assert!(x.0 && x.1.contains(t), "{} sem {t:?}:\n{}", x.0, x.1);
    tem(com("flex", &|v| v.definir("h", "")), "está vazio");
    tem(com("est", &|v| v.definir("desp", "abc")), "Desprezar o topo: \"abc\" não é um número");
    tem(com("flex", &|v| v.definir("delta", "0,9x")), "\"0,9x\" não é um número");
    tem(com("cont", &|v| v.def_cel("vaos", 0, 0, "")), "L: está vazio");
    // N da sondagem aceita texto; campo opcional pode ficar em branco; nome não é número
    assert!(!com("est", &|v| v.def_cel("spt1", 0, 1, "PH")).0);
    assert!(!com("pil", &|v| v.definir("nome", "Pilar A")).0);
}

// ---------- arquivos salvos e texto colado ----------
use serde_json::{json, Value};

/// Todos os caminhos dentro do arquivo.
fn caminhos(v: &Value, base: &str, o: &mut Vec<String>) {
    let mut desce = |k: String, x: &Value| { let c = format!("{base}/{}", k.replace('~', "~0").replace('/', "~1")); o.push(c.clone()); caminhos(x, &c, o); };
    match v { Value::Object(m) => m.iter().for_each(|(k, x)| desce(k.clone(), x)), Value::Array(l) => l.iter().enumerate().for_each(|(i, x)| desce(i.to_string(), x)), _ => {} }
}

fn estragar(j: &Value, s: &mut Sorte) -> (Value, String) {
    let (mut j, mut hist) = (j.clone(), String::new());
    for _ in 0..1 + s.n(3) {
        let mut l = vec![];
        caminhos(&j, "", &mut l);
        if l.is_empty() { break; }
        let c = l[s.n(l.len())].clone();
        if s.n(9) == 0 {
            let (pai, k) = c.rsplit_once('/').unwrap();
            match j.pointer_mut(pai) { Some(Value::Object(m)) => { m.remove(k); } Some(Value::Array(a)) => { a.remove(k.parse().unwrap()); } _ => {} }
            hist += &format!(" sem {c}");
        } else {
            let v = [json!(null), json!(""), json!("x"), json!(-1), json!(1e9), json!([]), json!({}), json!("0"), json!([[1, 2], "a"])][s.n(9)].clone();
            hist += &format!(" {c}={v}");
            *j.pointer_mut(&c).unwrap() = v;
        }
    }
    (j, hist)
}

/// Estraga cada arquivo várias vezes e chama `usar`, que devolve os textos que a pessoa veria.
fn estragados(nome: &str, arquivos: &[Value], vezes: usize, usar: &dyn Fn(&Value) -> Vec<String>) {
    let n = std::env::var("FCE_SORTEIOS").ok().and_then(|x| x.parse().ok()).unwrap_or(vezes);
    let mut s = Sorte(0xD1B5_4A32_D192_ED03);
    let mut ruins = std::collections::BTreeMap::new();
    for i in 0..n {
        let (j, hist) = estragar(&arquivos[i % arquivos.len()], &mut s);
        match catch_unwind(AssertUnwindSafe(|| usar(&j))) {
            Err(e) => { let m = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|x| x.to_string())).unwrap_or_default(); ruins.insert(format!("TRAVOU: {m}"), hist); }
            Ok(l) => for t in l { if let Some(x) = sujo(&t) { ruins.insert(x.chars().filter(|c| !c.is_ascii_digit()).collect(), hist.clone()); } },
        }
    }
    let l: Vec<String> = ruins.iter().map(|(a, h)| format!("{a}\n      com{}", h.chars().take(400).collect::<String>())).collect();
    assert!(l.is_empty(), "{nome}: {} problemas\n  {}", l.len(), l.iter().take(15).cloned().collect::<Vec<_>>().join("\n  "));
}

#[test]
fn projeto_estragado() {
    use fce_app::projeto as pj;
    estragados("projeto", &[pj::exemplo()], 120, &|j| {
        let (mut p, notas) = match pj::importar(j) { Ok(x) => x, Err(e) => return vec![e] };
        let mut o = notas;
        let c = pj::resumo(&p);
        o.extend(pj::comparar(&p, &c).iter().map(|x| format!("{} {}", x.elemento, x.nome)));
        o.extend(pj::dxf(&p).2);
        pj::situacao(&p);
        pj::plano_materiais(&p);
        let (a, b) = pj::atualizar(&mut p);
        o.extend(a); o.extend(b);
        let r = fce_app::modulos::projeto::relatorio(&p, false);
        o.push(fce_app::doc::texto_simples(&r.blocos, false));
        o.push(r.memoria);
        o
    });
}

#[test]
fn beta_estragado() {
    use fce_app::{betas, projeto as pj};
    let l: Vec<Value> = serde_json::from_str::<Vec<Value>>(include_str!("betas.json")).unwrap().into_iter().map(|x| x["arquivo"].clone()).collect();
    estragados("beta", &l, 300, &|j| {
        if !betas::eh(j) { return vec![]; }
        match betas::ler(j) {
            Err(e) => vec![e],
            Ok(l) => l.into_iter().flat_map(|x| {
                let mut o = x.notas;
                let mut p = pj::novo();
                match pj::acrescentar(&mut p, x.modulo, x.dados, "A") { Ok(_) => o.push(fce_app::modulos::projeto::relatorio(&p, false).memoria), Err(e) => o.push(e) }
                o
            }).collect(),
        }
    });
}

#[test]
fn caso_estragado() {
    let l: Vec<Value> = fce_app::modulos::todos().iter().filter(|m| !["proj", "dic"].contains(&m.id()))
        .map(|m| json!({ "modulo": m.id(), "valores": Valores::novo(&m.formulario(false), false).exportar() })).collect();
    estragados("caso", &l, 700, &|j| {
        let Some(m) = j["modulo"].as_str().and_then(fce_app::modulos::por_id) else { return vec![] };
        let mut v = Valores::novo(&m.formulario(false), false);
        v.importar(&fce_app::modulos::caso_atual(m.id(), j["valores"].clone()));
        let r = fce_app::modulos::calcular(m.as_ref(), &v);
        vec![fce_app::doc::texto_simples(&r.blocos, false), r.memoria]
    });
}

#[test]
fn texto_colado() {
    let mut s = Sorte(77);
    let p = ["1", "2,5", "-3", "abc", "", "PH", "Areia", "1.234,5", "\t", "\t", ";", "\n", "\r\n", " ", "é", "0", "1e99", "Livre"];
    for m in fce_app::modulos::todos() {
        let f = m.formulario(false);
        for c in f.campos() {
            let Tipo::Grade(g) = &c.tipo else { continue };
            for _ in 0..60 {
                let txt: String = (0..s.n(30)).map(|_| p[s.n(p.len())]).collect();
                let Ok(l) = fce_app::colar::ler(&txt, g) else { continue };
                assert!(l.linhas.len() <= g.max && l.linhas.iter().all(|x| x.len() == g.colunas.len()), "{} {}: {txt:?}", m.id(), c.id);
                if m.id() == "proj" { continue; }
                let mut v = Valores::novo(&f, false);
                v.def_grade(&c.id, l.linhas);
                let r = fce_app::modulos::calcular(m.as_ref(), &v);
                if let Some(x) = sujo(&fce_app::doc::texto_simples(&r.blocos, false)) { panic!("{} {}: {x}\n{txt:?}", m.id(), c.id); }
            }
        }
    }
}
