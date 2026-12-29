//! Viga · Flexão composta (NBR 6118).
//! Usa o motor `fce_core::composta` diretamente (a curva de interação M × N precisa de `contexto` e `envoltoria`).
use super::{base_normativa, erros, fm, memoria, opcao_aco, opcoes_fck, vazio, Modulo, Resultado};
use crate::doc::*;
use crate::formulario::*;
use fce_core::composta::{self as cp, Dimensionamento, ErroDim, ErroVerif};

pub struct Composta;

/// Bitola com uma casa decimal quando preciso (6,3 · 12,5 · 16).
fn fp(p: f64) -> String { format!("{}", (p * 10.0).round() / 10.0).replace('.', ",") }

impl Modulo for Composta {
    fn id(&self) -> &'static str { "fc" }
    fn titulo(&self) -> &'static str { "Flexão composta" }
    fn grupo(&self) -> &'static str { "Vigas" }
    fn avulsa(&self) -> bool { true }

    fn formulario(&self, kgf: bool) -> Formulario {
        Formulario { secoes: vec![
            secao("Seção", vec![
                alterna("secao", vec![op("R", "Retangular"), op("T", "T")], "R"),
                num("bw", "b (bw na seção T)", Some("cm"), "25"), num("h", "h", Some("cm"), "50"),
                num("bf", "bf (mesa)", Some("cm"), "80").se("secao", "T"), num("hf", "hf (mesa)", Some("cm"), "10").se("secao", "T"),
                num("dsup", "d' face superior", Some("cm"), "4"), num("dinf", "d' face inferior", Some("cm"), "4"),
            ], "d' é a distância do centro das barras à borda mais próxima (cobrimento + estribo + metade da bitola). Seção T com a mesa em cima; para momento negativo a mesa fica tracionada e não colabora. Informe bf já como largura colaborante."),
            secao("Materiais e coeficientes", vec![
                lista("fck", "Concreto", opcoes_fck(kgf), "30"),
                lista("fyk", "Aço", vec![opcao_aco("CA-50", 500, kgf), opcao_aco("CA-60", 600, kgf), opcao_aco("CA-25", 250, kgf)], "500"),
                num("gc", "γc", None, "1,4"), num("gs", "γs", None, "1,15"), num("gf", "γf", None, "1,4"),
            ], ""),
            secao("Esforços", vec![
                alterna("esf", vec![op("k", "Característicos (× γf)"), op("d", "De cálculo")], "k"),
                num("N", "N", Some("kN"), "800"), num("M", "M", Some("kN·m"), "120"),
            ], "N positivo comprime, negativo traciona. M positivo traciona a face inferior; M negativo, a superior (As fica sempre na face tracionada ou menos comprimida). Informe esforços que já incluam momento mínimo e efeitos de 2ª ordem, se for o caso."),
            secao("Modo", vec![
                alterna("modo", vec![op("dim", "Dimensionar"), op("ver", "Verificar armadura")], "dim"),
                num("asVer", "As (tracionada / inf.)", Some("cm²"), "12").se("modo", "ver"),
                num("aslVer", "A's (comprimida / sup.)", Some("cm²"), "4").se("modo", "ver"),
            ], ""),
            secao("Critério", vec![
                lista("elem", "Elemento", vec![op("pilar", "Pilar / compressão"), op("viga", "Viga ou laje com N")], "pilar"),
                lista("diag", "Diagrama do concreto", vec![op("ret", "Retangular"), op("par", "Parábola-retângulo")], "ret"),
            ], "Pilar: sem limite de x/d; armadura mínima máx(0,15·Nd/fyd; 0,4 % de Ac) e máxima de 8 % de Ac (17.3.5.3). Viga ou laje: limita x/d a 0,45 (fck ≤ 50 MPa) ou 0,35 (dutilidade, 14.6.4.3) e usa a armadura mínima de viga (17.3.5.2). O diagrama retangular simplificado (17.2.2) é o mesmo de Vigas › Flexão; a parábola-retângulo (8.2.10.1) é a mesma da aba Pilares."),
        ] }
    }

    fn calcular(&self, v: &Valores) -> Resultado {
        let m = |k: &str| if vazio(v, k) { 0.0 } else { v.num(k) };
        let inp = cp::Entrada {
            secao: v.txt("secao").to_string(), fck: v.num("fck"), fyk: v.num("fyk"), gc: v.num("gc"), gs: v.num("gs"), gf: v.num("gf"),
            bw: v.num("bw"), h: v.num("h"), bf: Some(v.num("bf")), hf: Some(v.num("hf")), dl: v.num("dsup"), dls: Some(v.num("dinf")),
            N: m("N"), M: m("M"), esf: Some(v.txt("esf").to_string()), elem: Some(v.txt("elem").to_string()), diag: Some(v.txt("diag").to_string()),
        };
        let ev = cp::validar(&inp);
        if !ev.is_empty() { return erros(&ev); }
        if v.txt("modo") == "ver" { verificar(v, &inp) } else { dimensionar(v, &inp) }
    }
}

/// Resultado sem solução ou com a armadura recusada: chip vermelho com o título e a explicação em verificações.
fn falha(titulo: &str, lista: Vec<String>) -> Resultado {
    Resultado {
        blocos: vec![
            Bloco::Status { chips: vec![chip(Tom::Ruim, titulo)], texto: "Veja a explicação abaixo.".into() },
            Bloco::Checks(lista.into_iter().map(|e| check(Tom::Ruim, e)).collect()),
        ],
        recusado: true,
        ..Default::default()
    }
}

fn verificar(v: &Valores, inp: &cp::Entrada) -> Resultado {
    let as_v = v.num("asVer");
    let asl_v = if vazio(v, "aslVer") { 0.0 } else { v.num("aslVer") };
    if !(as_v >= 0.0) || !(asl_v >= 0.0) || as_v + asl_v <= 0.0 { return erros(&["Informe As e/ou A's positivos para verificar.".to_string()]); }
    let vr = match cp::verificar(inp, as_v, asl_v) {
        Ok(x) => x,
        Err(ErroVerif::Recusa(r)) => return erros(&r.erros),
        Err(ErroVerif::Falha(f)) => {
            let t = match f.motivo.as_str() {
                "tracao" => "A armadura informada não resiste à força normal de tração.",
                "compressao" => "A seção não resiste à força normal de compressão.",
                _ => "Não resiste.",
            };
            return falha("Não atende", vec![t.to_string()]);
        }
    };
    let cx = cp::contexto(inp, None);
    let pass_m = vr.razao >= 1.0 - 1e-9;
    let pass_d = vr.dut != Some(false);
    let ok = pass_m && pass_d;
    let min_v = if v.txt("elem") == "viga" { 0.0015 * cx.inp.bw * cx.inp.h } else { 0.004 * cx.sec.Ac };
    let abaixo = as_v + asl_v < min_v - 1e-9;
    let texto = format!("MRd = {} kN·m · Md = {} kN·m · x/d = {}", fm(vr.MRd, 1), fm(vr.Md, 1), fm(vr.xd, 3));
    let chip_s = if ok { if abaixo { chip(Tom::Aviso, "Atende (abaixo do mínimo)") } else { chip(Tom::Ok, "Atende") } } else { chip(Tom::Ruim, "Não atende") };
    let mut blocos = vec![Bloco::Status { chips: vec![chip_s], texto }];
    blocos.push(Bloco::Kpis(vec![
        kpi("MRd", fm(vr.MRd, 1), Some("kN·m"), "resistente para N = Nd"),
        kpi("Md / MRd", fm(if vr.Md > 0.0 { 1.0 / vr.razao } else { 0.0 }, 2), None, format!("Md = {} kN·m", fm(vr.Md, 1))),
        kpi("x / d", fm(vr.xd, 3), None, format!("x = {} cm", fm(vr.x, 1))),
        kpi("As + A's", fm(as_v + asl_v, 2), Some("cm²"), format!("As {} · A's {}", fm(as_v, 2), fm(asl_v, 2))),
    ]));
    let mut c = vec![if pass_m { check(Tom::Ok, format!("MRd = {} kN·m ≥ Md = {} kN·m.", fm(vr.MRd, 1), fm(vr.Md, 1))) }
                     else { check(Tom::Ruim, format!("MRd = {} kN·m < Md = {} kN·m.", fm(vr.MRd, 1), fm(vr.Md, 1))) }];
    if vr.dut.is_some() {
        c.push(if pass_d { check(Tom::Ok, format!("Ductilidade (viga/laje): x/d = {} ≤ {}.", fm(vr.xd, 3), fm(cx.m.xiLim, 2))) }
               else { check(Tom::Ruim, format!("x/d = {} excede o limite de ductilidade ({}).", fm(vr.xd, 3), fm(cx.m.xiLim, 2))) });
    }
    if abaixo { c.push(check(Tom::Aviso, format!("As + A's = {} cm² está abaixo da armadura mínima ({} cm²).", fm(as_v + asl_v, 2), fm(min_v, 2)))); }
    blocos.push(Bloco::Checks(c));
    let rot = format!("As {} + A's {} cm²", fm(as_v, 2), fm(asl_v, 2));
    blocos.push(Bloco::Titulo("Diagrama de interação M × N".into()));
    blocos.push(Bloco::Figura(Figura { svg: fig_mn(&cx, cx.Nd, cx.Md, as_v, asl_v, ok, &rot, v.kgf), legenda: LEGENDA_MN.into() }));
    let passos = vec![
        "VERIFICAÇÃO EM FLEXÃO NORMAL COMPOSTA".to_string(),
        format!("Nd = {} kN · Md = {} kN·m", fm(cx.Nd, 1), fm(vr.Md, 1)),
        format!("As = {} cm², A's = {} cm²", fm(as_v, 2), fm(asl_v, 2)),
        format!("MRd = {} kN·m · x/d = {}", fm(vr.MRd, 1), fm(vr.xd, 3)),
    ];
    Resultado { blocos, memoria: memoria("fc", &passos), base: base(), json: serde_json::to_value(&vr).unwrap_or_default(), entrada: Default::default(), ..Default::default() }
}

const LEGENDA_MN: &str = "Região sombreada: pares (M, N) que a seção com a armadura do arranjo escolhido resiste; M positivo traciona a face de As. Linha tracejada: N = Nd. Ponto: (Md, Nd), verde dentro e vermelho fora.";

fn base() -> Vec<Bloco> {
    base_normativa("composta", &[
        "Seção retangular ou T com duas camadas de armadura (As e A's), simplificação usual; barras intermediárias nas faces laterais não entram no cálculo. Para pilares com barras nos quatro lados e flexão oblíqua, use a aba Pilares.",
        "Os esforços são os informados: o momento mínimo de 1ª ordem e os efeitos locais de 2ª ordem de pilares esbeltos não são calculados aqui (a aba Pilares os calcula).",
        "O programa escolhe o plano de deformação de ELU que dá a menor soma As + A's; se o concreto sozinho resiste, a armadura calculada é nula e vale a mínima.",
        "Conferido contra Vigas › Flexão (N = 0), contra formas fechadas (tração, compressão centrada) e contra integração por tiras (N e M: equilíbrio e minimalidade em 530 projetos).",
        "Concreto deslocado pelas barras comprimidas não é descontado.",
    ], None)
}

/// Um arranjo por bitola: número de barras em cada face e verificação do ELU com as áreas efetivas.
struct Arranjo {
    phi: f64, n_as: usize, n_al: usize, as_ef: f64, al_ef: f64, cabe: bool,
    /// (razão MRd/Md, MRd em kN·m) quando a seção equilibra Nd.
    v: Option<(f64, f64)>, ok: bool, rot: String,
}

impl Arranjo {
    fn bom(&self) -> bool { self.ok && self.cabe }
}

fn larg_face(g: &cp::Geo, topo: bool) -> f64 { if g.tipo == "T" { if topo { g.bf } else { g.bw } } else { g.bw } }

fn arranjos(r: &Dimensionamento) -> Vec<Arranjo> {
    let c = &r.ctx;
    let g = &r.geo;
    let topo_as = c.inv;
    let (w_as, w_al) = (larg_face(g, topo_as), larg_face(g, !topo_as));
    let (e_as, e_al) = if topo_as { (c.dTop, c.dBot) } else { (c.dBot, c.dTop) };
    cp::BITOLAS.iter().map(|&phi| {
        let a1 = std::f64::consts::PI * (phi / 10.0).powi(2) / 4.0;
        let n_as = if r.AsAdot > 1e-9 { ((r.AsAdot / a1 - 1e-9).ceil().max(2.0)) as usize } else { 0 };
        let n_al = if r.AslAdot > 1e-9 { ((r.AslAdot / a1 - 1e-9).ceil().max(2.0)) as usize } else { 0 };
        let (as_ef, al_ef) = (n_as as f64 * a1, n_al as f64 * a1);
        let amin = 2.0f64.max(phi / 10.0).max(1.2 * 1.9);
        let cabe_f = |n: usize, w: f64, e: f64| n <= 1 || (w - 2.0 * e) / (n as f64 - 1.0) >= phi / 10.0 + amin - 1e-9;
        let cabe = cabe_f(n_as, w_as, e_as) && cabe_f(n_al, w_al, e_al);
        let vr = cp::verificar(&c.inp, as_ef, al_ef).ok();
        let ok = vr.as_ref().map(|x| x.razao >= 1.0 - 1e-9 && x.dut != Some(false)).unwrap_or(false);
        let rot = format!("{}{}", if n_as > 0 { format!("{n_as} Ø{}", fp(phi)) } else { "—".into() }, if n_al > 0 { format!(" + {n_al} Ø{}", fp(phi)) } else { String::new() });
        Arranjo { phi, n_as, n_al, as_ef, al_ef, cabe, v: vr.map(|x| (x.razao, x.MRd)), ok, rot }
    }).collect()
}

fn cel_barras(n: usize, area: f64) -> String { if n > 0 { format!("{n} · {}", fm(area, 2)) } else { "—".into() } }

fn dimensionar(v: &Valores, inp: &cp::Entrada) -> Resultado {
    let r = match cp::dimensionar(inp) {
        Ok(r) => r,
        Err(ErroDim::Recusa(x)) => return erros(&x.erros),
        Err(ErroDim::Falha(f)) => return falha("Sem solução", f.erros.clone()),
    };
    let (pl, mat) = (&r.plano, &r.mat);
    let ops = arranjos(&r);
    let melhor = ops.iter().filter(|x| x.bom()).min_by(|a, b| {
        (a.as_ef + a.al_ef).partial_cmp(&(b.as_ef + b.al_ef)).unwrap_or(std::cmp::Ordering::Equal)
            .then((a.n_as + a.n_al).cmp(&(b.n_as + b.n_al)))
    });
    let o = melhor.or_else(|| ops.iter().find(|x| x.ok)).unwrap_or(&ops[0]);
    let folga = r.folga;
    let tax_ok = r.checaMax;
    let (face_as, face_al) = if r.face == "inferior" { ("inferior", "superior") } else { ("superior", "inferior") };

    let status = if !tax_ok {
        Bloco::Status { chips: vec![chip(Tom::Ruim, "Seção insuficiente")], texto: format!("As + A's = {} cm² passa do máximo de {} cm²: aumente a seção.", fm(r.totAdot, 1), fm(r.AsMax, 1)) }
    } else if folga {
        Bloco::Status { chips: vec![chip(Tom::Ok, "Dimensionado")], texto: format!("O concreto resiste sozinho; vale a armadura mínima ({} cm²).", fm(r.totAdot, 2)) }
    } else {
        Bloco::Status { chips: vec![chip(Tom::Ok, "Dimensionado")], texto: format!("As = {} cm² · A's = {} cm² (face {face_as} tracionada)", fm(r.AsAdot, 2), fm(r.AslAdot, 2)) }
    };
    let mut blocos = vec![status];
    blocos.push(Bloco::Kpis(vec![
        kpi(&format!("As · face {face_as}"), fm(r.AsAdot, 2), Some("cm²"), if r.AsAdot > r.As + 1e-9 { format!("calculada {} (mínima adotada)", fm(r.As, 2)) } else { "tracionada ou menos comprimida".into() }),
        kpi(&format!("A's · face {face_al}"), fm(r.AslAdot, 2), Some("cm²"), if r.AslAdot > r.Asl + 1e-9 { format!("calculada {} (mínima adotada)", fm(r.Asl, 2)) } else { "comprimida".into() }),
        kpi("x / d", fm(pl.xd, 2), None, format!("domínio {}", pl.dominio)),
        kpi("Taxa", fm(r.rho * 100.0, 2), Some("%"), format!("limite {} %", if r.pilar { 8 } else { 4 })),
    ]));

    // verificações
    let enq = |c: u8| match c {
        1 => "Caso 1: flexão com armadura tracionada.",
        2 => "Caso 2: compressão com As nula (só A's é necessária).",
        3 => "Caso 3: seção inteira comprimida.",
        _ => "Caso 4: tração.",
    };
    let mut c: Vec<Check> = Vec::new();
    c.push(check(Tom::Info, format!("Nd = {} kN ({}), Md = {} kN·m{}. {}", fm(r.Nd, 0), if r.Nd >= 0.0 { "compressão" } else { "tração" }, fm(r.Md, 1),
        if r.invertida { " (face superior tracionada)" } else { "" }, enq(r.caso))));
    if folga { c.push(check(Tom::Ok, format!("Concreto resiste sem armadura calculada (domínio {}): a armadura vem do mínimo.", pl.dominio))); }
    else {
        c.push(check(Tom::Ok, format!("Plano de deformação: domínio {} ({}){}.", pl.dominio, pl.rotDominio,
            if pl.x > 0.0 { format!(", x = {} cm", fm(pl.x, 1)) } else { ", sem compressão no concreto".to_string() })));
    }
    if r.ctx.lim.is_some() {
        let ok = pl.xd <= mat.xiLim + 1e-9;
        c.push(check(if ok { Tom::Ok } else { Tom::Ruim }, format!("Dutilidade: x/d = {} ≤ {} (14.6.4.3).{}", fm(pl.xd, 3), fm(mat.xiLim, 2),
            if !folga && (pl.xd - mat.xiLim).abs() < 1e-6 { " O limite governa: A's foi acrescentada." } else { "" })));
    }
    if !folga && r.Asl > 1e-9 && r.ctx.lim.is_none() && pl.el.abs() > 0.0 && pl.sl.abs() < mat.fyd - 1e-9 {
        c.push(check(Tom::Info, format!("A's trabalha com σ's = {} MPa, abaixo de fyd ({} MPa).", fm(pl.sl * 10.0, 0), fm(mat.fyd * 10.0, 0))));
    }
    if r.pilar {
        let ok = r.total >= r.AsMin - 1e-9;
        c.push(check(if ok { Tom::Ok } else { Tom::Info }, format!("As + A's calculada = {} cm² {} As,mín = {} cm²{}", fm(r.total, 2), if ok { "≥" } else { "<" }, fm(r.AsMin, 2),
            if ok { "." } else { ": adotada a mínima, repartida meio a meio." })));
    } else {
        let ok = r.As >= r.AsMin - 1e-9;
        c.push(check(if ok { Tom::Ok } else { Tom::Info }, format!("As calculada = {} cm² {} As,mín = {} cm² (Md,mín = {} kN·m).{}", fm(r.As, 2), if ok { "≥" } else { "<" }, fm(r.AsMin, 2),
            fm(r.minInfo.MdMin.unwrap_or(f64::NAN) / 100.0, 1), if ok { "" } else { " Adotada a mínima." })));
    }
    c.push(check(if tax_ok { Tom::Ok } else { Tom::Ruim }, format!("As + A's adotada = {} cm² {} {} de Ac = {} cm².", fm(r.totAdot, 2), if tax_ok { "≤" } else { ">" },
        if r.pilar { "As,máx = 8 %" } else { "4 %" }, fm(r.AsMax, 2))));
    for a in &r.avisos { c.push(check(Tom::Aviso, a.clone())); }
    match o.v {
        Some((razao, mrd)) => c.push(check(if o.ok { Tom::Ok } else { Tom::Ruim }, format!("Com {} (As,ef = {}, A's,ef = {} cm²): MRd = {} kN·m para N = Nd, Md/MRd = {}.",
            o.rot, fm(o.as_ef, 2), fm(o.al_ef, 2), fm(mrd, 1), fm(1.0 / razao, 2)))),
        None => c.push(check(Tom::Ruim, format!("Com {} a seção não chega a resistir à força normal de cálculo.", o.rot))),
    }
    c.push(if o.cabe { check(Tom::Ok, "As barras cabem em uma camada, com espaçamento livre de pelo menos 2 cm, φ ou 1,2·dmáx (19 mm).") }
           else { check(Tom::Aviso, "As barras não cabem em uma só camada com o espaçamento mínimo: use outra bitola ou duas camadas (aí d' é maior que o informado e o cálculo deve ser refeito).") });

    // tabela por bitola
    let linhas: Vec<Vec<String>> = ops.iter().map(|x| {
        let on = std::ptr::eq(x, o);
        let b = |s: String| if on { format!("**{s}") } else { s };
        let sit = if x.bom() { "@ok atende".to_string() } else { format!("@warn {}", if x.v.is_none() || !x.ok { "não resiste" } else { "não cabe" }) };
        vec![b(format!("Ø{}", fp(x.phi))), b(cel_barras(x.n_as, x.as_ef)), b(cel_barras(x.n_al, x.al_ef)),
             b(x.v.map(|(rz, _)| fm(1.0 / rz, 2)).unwrap_or_else(|| "—".into())), sit]
    }).collect();
    let tabela = Tabela { cab: vec![col("Bitola", None, false), col("As (n · cm²)", None, true), col("A's (n · cm²)", None, true), col("Md / MRd", None, true), col("Situação", None, false)], linhas };

    blocos.push(Bloco::Colunas(
        vec![Bloco::Figura(Figura { svg: fig_secao(&r, o), legenda: "Seção em escala, zona comprimida sombreada e diagrama de deformações".into() })],
        vec![Bloco::Checks(c)],
    ));
    blocos.push(Bloco::Titulo("Arranjo por bitola".into()));
    blocos.push(Bloco::Tabela(tabela));
    blocos.push(Bloco::Nota("Cada célula: número de barras · área efetiva (cm²). Número de barras = o menor que cobre a área adotada, com pelo menos 2 por face. \"Md/MRd\" refaz o ELU com a área efetiva (≤ 1 atende). Em negrito, o arranjo mostrado no desenho: a bitola de menor área total que atende e cabe em uma camada.".into()));
    blocos.push(Bloco::Titulo("Diagrama de interação M × N".into()));
    blocos.push(Bloco::Figura(Figura { svg: fig_mn(&r.ctx, r.Nd, r.Mdabs, o.as_ef, o.al_ef, o.ok, &o.rot, v.kgf), legenda: LEGENDA_MN.into() }));

    let memo = memoria_dim(&r, o);
    Resultado { blocos, memoria: memoria("fc", &memo), base: base(), json: serde_json::to_value(&r).unwrap_or_default(), entrada: Default::default(), ..Default::default() }
}

fn memoria_dim(r: &Dimensionamento, o: &Arranjo) -> Vec<String> {
    let f = fm;
    let (c, g, m, pl) = (&r.ctx, &r.geo, &r.mat, &r.plano);
    let i = &c.inp;
    let mut l: Vec<String> = Vec::new();
    l.push(format!("Seção {} · Ac = {} cm²", if g.tipo == "T" { format!("T: bw = {}, h = {}, bf = {}, hf = {} cm", f(g.bw, 1), f(g.h, 1), f(g.bf, 1), f(g.hf, 1)) } else { format!("retangular {} × {} cm", f(g.bw, 1), f(g.h, 1)) }, f(g.Ac, 1)));
    l.push(format!("d' (face superior) = {} cm · d' (face inferior) = {} cm", f(c.dTop, 1), f(c.dBot, 1)));
    l.push(format!("Materiais: fck = {} MPa, fcd = {} MPa, ηc = {} · aço fyk = {} MPa, fyd = {} MPa, Es = 210 GPa, εyd = {} ‰", f(m.fck, 0), f(m.fcd, 2), f(m.etac, 3), f(m.fyk, 0), f(m.fyd * 10.0, 1), f(m.eyd * 1000.0, 2)));
    if c.diag == "ret" {
        l.push(format!("Concreto: bloco retangular y = λ·x com λ = {}, σcd = αc·ηc·fcd = {} × {} × {} MPa = {} MPa", f(m.lambda, 3), f(m.alphac, 2), f(m.etac, 3), f(m.fcd, 2), f(m.sigR * 10.0, 2)));
    } else {
        l.push(format!("Concreto: parábola-retângulo, pico 0,85·ηc·fcd = {} MPa, εc2 = {} ‰, εcu = {} ‰, n = {}", f(m.sig0 * 10.0, 2), f(m.ec2 * 1000.0, 2), f(m.ecu * 1000.0, 2), f(m.n, 2)));
    }
    l.push(String::new());
    let esf_k = i.esf.as_deref() == Some("k");
    l.push(format!("Esforços{}{}", if esf_k { format!(": Nd = {} × {} kN = {} kN · Md = {} × {} kN·m = {} kN·m", f(i.gf, 2), f(i.N, 1), f(r.Nd, 1), f(i.gf, 2), f(i.M, 1), f(r.Md, 1)) }
        else { format!(" de cálculo: Nd = {} kN · Md = {} kN·m", f(r.Nd, 1), f(r.Md, 1)) },
        if r.invertida { " (M < 0: face superior tracionada; seção refletida para o cálculo)" } else { "" }));
    l.push(format!("As na face {} (d = {} cm), A's na face oposta (d' = {} cm)", r.face, f(g.d, 2), f(g.dl, 2)));
    l.push(String::new());
    l.push(format!("Para cada plano de deformação de ELU (reta a, domínios 1 a 5 e reta b) o equilíbrio de N e de M dá As e A's; vale o plano de menor As + A's com As ≥ 0 e A's ≥ 0{}.",
        match c.lim { Some(lim) => format!(", e x ≤ {}·d = {} cm (14.6.4.3)", f(m.xiLim, 2), f(lim, 2)), None => String::new() }));
    if r.folga { l.push(format!("O concreto sozinho resiste a (Nd, Md): armadura calculada nula (domínio {}).", pl.dominio)); }
    else {
        l.push(format!("Plano: domínio {} ({}) · x = {} cm, x/d = {} · εc(borda comprimida) = {} ‰", pl.dominio, pl.rotDominio, f(pl.x, 2), f(pl.xd, 3), f(pl.et * 1000.0, 2)));
        l.push(format!("εs = {} ‰ → σs = {} MPa · ε's = {} ‰ → σ's = {} MPa", f(pl.es * 1000.0, 2), f(pl.ss * 10.0, 1), f(pl.el * 1000.0, 2), f(pl.sl * 10.0, 1)));
        l.push(format!("As = {} cm² · A's = {} cm² · total = {} cm²", f(r.As, 2), f(r.Asl, 2), f(r.total, 2)));
    }
    let mi = &r.minInfo;
    let n = |x: Option<f64>| x.unwrap_or(f64::NAN);
    if r.pilar {
        l.push(if mi.regra == "pilar" {
            format!("As,mín = máx(0,15·Nd/fyd; 0,004·Ac) = máx({}; {}) = {} cm² · As,máx = 0,08·Ac = {} cm²", f(n(mi.a), 2), f(n(mi.b), 2), f(r.AsMin, 2), f(r.AsMax, 2))
        } else {
            format!("Tração: sem mínimo específico na norma; adotada a taxa absoluta 0,15 %·Ac = {} cm², escolha do programa · As,máx = 0,08·Ac = {} cm²", f(r.AsMin, 2), f(r.AsMax, 2))
        });
    } else {
        l.push(format!("W0 = {} cm³, Md,mín = 0,8·W0·fctk,sup = {} kN·m → As(Md,mín) = {} cm² · piso 0,15 %·Ac = {} cm² → As,mín = {} cm² · As + A's ≤ 4 %·Ac = {} cm²",
            f(n(mi.W0), 0), f(n(mi.MdMin) / 100.0, 1), f(n(mi.AsMdMin), 2), f(n(mi.piso), 2), f(r.AsMin, 2), f(r.AsMax, 2)));
    }
    l.push(format!("Adotadas para detalhar: As = {} cm² · A's = {} cm² (total {} cm², ρ = {} %)", f(r.AsAdot, 2), f(r.AslAdot, 2), f(r.totAdot, 2), f(r.rho * 100.0, 2)));
    l.push(String::new());
    l.push(format!("Arranjo {}: As,ef = {} cm², A's,ef = {} cm²{}", o.rot, f(o.as_ef, 2), f(o.al_ef, 2),
        match o.v { Some((rz, mrd)) => format!(" → MRd = {} kN·m para N = Nd; Md/MRd = {}", f(mrd, 1), f(1.0 / rz, 3)), None => String::new() }));
    l
}

// ---------- figuras ----------

pub(super) fn passo_nice(max: f64, alvo: f64) -> f64 {
    let raw = max / alvo;
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    (if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 2.5 { 2.5 } else if f <= 5.0 { 5.0 } else { 10.0 }) * mag
}

fn pos_barras(n: usize, x0: f64, x1: f64) -> Vec<f64> {
    // com esforço absurdo a conta pede milhões de barras: no desenho, 200 já se encostam
    match n.min(200) {
        0 => vec![],
        1 => vec![(x0 + x1) / 2.0],
        n => (0..n).map(|i| x0 + (x1 - x0) * i as f64 / (n as f64 - 1.0)).collect(),
    }
}

/// Seção em escala (orientação real: mesa em cima), barras, zona comprimida e diagrama de deformações.
fn fig_secao(r: &Dimensionamento, o: &Arranjo) -> String {
    let (g, c, pl) = (&r.geo, &r.ctx, &r.plano);
    let hh_cm = g.h;
    let ww_cm = if g.tipo == "T" { g.bf } else { g.bw };
    let inv = c.inv;
    let s = (150.0 / ww_cm).min(190.0 / hh_cm);
    let (ml, mt, mb) = (40.0, 24.0, 52.0);
    let (w, hh) = (ww_cm * s, hh_cm * s);
    let sx = ml + w + 30.0;
    let vw = sx + 142.0;
    let vh = mt + hh + mb;
    let cx = ml + w / 2.0;
    let yd = |ym: f64| mt + (if inv { hh_cm - ym } else { ym }) * s;
    let yo = |y: f64| mt + y * s;
    let mut t = String::new();
    t += &format!("<svg viewBox=\"0 0 {vw:.1} {vh:.1}\" width=\"{vw:.0}\">");
    let (xw0, xw1, xf0, xf1, yh) = (cx - g.bw * s / 2.0, cx + g.bw * s / 2.0, ml, ml + w, yo(g.hf));
    let path = if g.tipo == "T" {
        format!("M{xf0:.1} {mt}H{xf1:.1}V{yh:.1}H{xw1:.1}V{:.1}H{xw0:.1}V{yh:.1}H{xf0:.1}Z", mt + hh)
    } else {
        format!("M{ml} {mt}H{:.1}V{:.1}H{ml}Z", ml + w, mt + hh)
    };
    t += &format!("<defs><clipPath id=\"fcclip\"><path d=\"{path}\"/></clipPath></defs>");
    t += &format!("<path d=\"{path}\" style=\"fill:var(--surface);stroke:none\"/>");
    // zona comprimida (equivalente)
    let xe = pl.x;
    let zb = if c.diag == "ret" { pl.y.min(hh_cm) } else { xe.min(hh_cm) };
    if xe > 1e-9 && zb > 0.0 {
        let ya = if inv { yo(hh_cm - zb) } else { yo(0.0) };
        let yb = if inv { yo(hh_cm) } else { yo(zb) };
        t += &format!("<rect x=\"{ml}\" y=\"{ya:.1}\" width=\"{w:.1}\" height=\"{:.1}\" clip-path=\"url(#fcclip)\" style=\"fill:var(--accent);opacity:.18\"/>", yb - ya);
    }
    t += &format!("<path d=\"{path}\" style=\"fill:none;stroke:var(--ink);stroke-width:1.6\"/>");
    // barras
    let phi = o.phi;
    let rb = (phi / 20.0 * s).max(2.4);
    let (n_as, n_al) = (o.n_as, o.n_al);
    let y_as = if inv { yo(c.dTop) } else { yo(hh_cm - c.dBot) };
    let y_al = if inv { yo(hh_cm - c.dBot) } else { yo(c.dTop) };
    let face_as_top = inv;
    let (w_as, w_al) = (larg_face(g, face_as_top), larg_face(g, !face_as_top));
    let e_a = (if face_as_top { c.dTop } else { c.dBot }) * s;
    let e_b = (if face_as_top { c.dBot } else { c.dTop }) * s;
    for x in pos_barras(n_as, cx - w_as * s / 2.0 + e_a.max(rb + 2.0), cx + w_as * s / 2.0 - e_a.max(rb + 2.0)) {
        t += &format!("<circle cx=\"{x:.1}\" cy=\"{y_as:.1}\" r=\"{rb:.1}\" style=\"fill:var(--ink)\"/>");
    }
    for x in pos_barras(n_al, cx - w_al * s / 2.0 + e_b.max(rb + 2.0), cx + w_al * s / 2.0 - e_b.max(rb + 2.0)) {
        t += &format!("<circle cx=\"{x:.1}\" cy=\"{y_al:.1}\" r=\"{rb:.1}\" style=\"fill:var(--ink)\"/>");
    }
    // cotas
    let yb2 = mt + hh + 16.0;
    t += &format!("<path class=\"dm\" d=\"M{ml} {yb2}H{:.1}M{ml} {}V{}M{:.1} {}V{}\"/>", ml + w, yb2 - 4.0, yb2 + 4.0, ml + w, yb2 - 4.0, yb2 + 4.0);
    let rot_b = if g.tipo == "T" { format!("bf = {} · bw = {}", fm(g.bf, 0), fm(g.bw, 0)) } else { format!("b = {}", fm(g.bw, 0)) };
    t += &format!("<text class=\"dt\" x=\"{cx:.1}\" y=\"{}\" text-anchor=\"middle\">{rot_b} cm</text>", yb2 + 15.0);
    t += &format!("<path class=\"dm\" d=\"M{} {mt}V{:.1}M{} {mt}H{}M{} {:.1}H{}\"/>", ml - 10.0, mt + hh, ml - 14.0, ml - 6.0, ml - 14.0, mt + hh, ml - 6.0);
    t += &format!("<text class=\"dt\" transform=\"translate({} {:.1}) rotate(-90)\" text-anchor=\"middle\">h = {} cm</text>", ml - 17.0, mt + hh / 2.0, fm(hh_cm, 0));
    // diagrama de deformações
    let (et, eb) = (pl.et, pl.et - pl.k * hh_cm);
    let emax = et.abs().max(eb.abs()).max(1e-9);
    let sc = 34.0 / emax;
    let xa = sx + 30.0;
    let (p_top, p_bot) = (yd(0.0), yd(hh_cm));
    t += &format!("<line x1=\"{xa}\" x2=\"{xa}\" y1=\"{mt}\" y2=\"{:.1}\" style=\"stroke:var(--muted);stroke-width:1\"/>", mt + hh);
    t += &format!("<path d=\"M{xa} {p_top:.1}H{:.1}L{:.1} {p_bot:.1}H{xa}Z\" style=\"fill:var(--accent);opacity:.16;stroke:none\"/>", xa + et * sc, xa + eb * sc);
    t += &format!("<path d=\"M{:.1} {p_top:.1}L{:.1} {p_bot:.1}\" style=\"fill:none;stroke:var(--accent);stroke-width:1.8\"/>", xa + et * sc, xa + eb * sc);
    let (y_es, y_el) = (yd(c.ys), yd(c.yl));
    let (xs, xl) = (xa + pl.es * sc, xa + pl.el * sc);
    t += &format!("<circle cx=\"{xs:.1}\" cy=\"{y_es:.1}\" r=\"3\" style=\"fill:var(--accent)\"/><circle cx=\"{xl:.1}\" cy=\"{y_el:.1}\" r=\"3\" style=\"fill:var(--accent)\"/>");
    let lab = |y: f64, txt: &str, dy: f64| format!("<text class=\"dt halo\" x=\"{}\" y=\"{:.1}\" text-anchor=\"start\">{txt}</text>", xa + 42.0, y + dy);
    t += &lab(y_es, &format!("εs {}‰", fm(pl.es * 1000.0, 2)), 4.0);
    t += &lab(y_el, &format!("ε's {}‰", fm(pl.el * 1000.0, 2)), 4.0);
    t += &lab(p_top, &format!("εc {}‰", fm(pl.et * 1000.0, 2)), if inv { 16.0 } else { -6.0 });
    if pl.x > 1e-9 && pl.x < hh_cm {
        let yn = yd(pl.x);
        t += &format!("<line x1=\"{ml}\" x2=\"{:.1}\" y1=\"{yn:.1}\" y2=\"{yn:.1}\" style=\"stroke:var(--muted);stroke-width:1;stroke-dasharray:4 3\"/>", xa + 36.0);
        t += &format!("<text class=\"dt halo\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"start\">x = {}</text>", ml + w + 4.0, yn - 4.0, fm(pl.x, 1));
    }
    t += &format!("<text class=\"lb\" x=\"{cx:.1}\" y=\"{}\" text-anchor=\"middle\" style=\"font-weight:600\">As {}{}</text>", yb2 + 33.0,
        if n_as > 0 { format!("{n_as} Ø{}", fp(phi)) } else { "—".into() }, if n_al > 0 { format!(" · A's {n_al} Ø{}", fp(phi)) } else { String::new() });
    t + "</svg>"
}

/// Envoltória M × N da seção com as armaduras adotadas (em kgf: eixos convertidos).
fn fig_mn(ctx: &cp::Ctx, nd: f64, mdabs: f64, as_ef: f64, al_ef: f64, ok: bool, rot: &str, kgf: bool) -> String {
    let fk = if kgf { crate::unid::KGF_KN } else { 1.0 };
    let (u_m, u_n) = if kgf { ("kgf·m", "kgf") } else { ("kN·m", "kN") };
    let (wv, hv, ml, mr, mt, mb) = (300.0, 250.0, 58.0, 12.0, 24.0, 38.0);
    let (pw, ph) = (wv - ml - mr, hv - mt - mb);
    let env: Vec<(f64, f64)> = cp::envoltoria(ctx, as_ef, al_ef, Some(240)).iter().map(|p| (p.M.max(0.0) / 100.0 * fk, p.N * fk)).collect();
    let (nd, md) = (nd * fk, mdabs / 100.0 * fk);
    let mmax = { let x = env.iter().map(|p| p.0).fold(md, f64::max) * 1.06; if x > 0.0 { x } else { 1.0 } };
    let nmx = env.iter().map(|p| p.1).fold(nd, f64::max);
    let nmn = env.iter().map(|p| p.1).fold(nd, f64::min);
    let sm = passo_nice(mmax, 4.0);
    let sn = passo_nice((nmx - nmn).max(1.0), 5.0);
    let mt_ = (mmax / sm - 1e-9).ceil() * sm;
    let mut nt = (nmx / sn - 1e-9).ceil() * sn;
    let nb = (nmn / sn + 1e-9).floor() * sn;
    if nt == nb { nt = nb + sn; }
    let x = |m: f64| ml + m / mt_ * pw;
    let y = |n: f64| mt + (nt - n) / (nt - nb) * ph;
    let mut t = format!("<svg viewBox=\"0 0 {wv} {hv}\" width=\"{wv}\">");
    let mut k = 0.0;
    while k * sm <= mt_ + 1e-9 {
        t += &format!("<line class=\"gd\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{mt}\" y2=\"{}\"/><text class=\"dt\" x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
            x(k * sm), x(k * sm), mt + ph, x(k * sm), mt + ph + 14.0, fm(k * sm, if sm < 1.0 { 1 } else { 0 }));
        k += 1.0;
    }
    let mut k = (nb / sn - 1e-9).ceil();
    while k * sn <= nt + 1e-9 {
        t += &format!("<line class=\"gd\" x1=\"{ml}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\"/><text class=\"dt\" x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
            ml + pw, y(k * sn), y(k * sn), ml - 5.0, y(k * sn) + 4.0, fm(k * sn, 0));
        k += 1.0;
    }
    t += &format!("<line class=\"bz\" x1=\"{ml}\" x2=\"{ml}\" y1=\"{mt}\" y2=\"{}\"/>", mt + ph);
    if nb < 0.0 { t += &format!("<line class=\"bz\" x1=\"{ml}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\"/>", ml + pw, y(0.0), y(0.0)); }
    let d: Vec<String> = env.iter().map(|p| format!("{:.1} {:.1}", x(p.0), y(p.1))).collect();
    t += &format!("<path class=\"dgf\" d=\"M{}Z\"/><path class=\"dgl\" d=\"M{}\"/>", d.join("L"), d.join("L"));
    t += &format!("<line x1=\"{ml}\" x2=\"{}\" y1=\"{:.1}\" y2=\"{:.1}\" style=\"stroke:var(--muted);stroke-width:1;stroke-dasharray:4 3\"/>", ml + pw, y(nd), y(nd));
    t += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4.2\" style=\"fill:{};stroke:var(--surface);stroke-width:1.2\"/>", x(md), y(nd), if ok { "var(--ok)" } else { "var(--bad)" });
    t += &format!("<text class=\"lb\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">M ({u_m})</text>", ml + pw / 2.0, hv - 5.0);
    t += &format!("<text class=\"lb\" transform=\"translate(11 {}) rotate(-90)\" text-anchor=\"middle\">N ({u_n})</text>", mt + ph / 2.0);
    t += &format!("<text class=\"lb\" x=\"{ml}\" y=\"14\" style=\"font-weight:600\">Armadura adotada: {rot}</text>");
    t + "</svg>"
}
