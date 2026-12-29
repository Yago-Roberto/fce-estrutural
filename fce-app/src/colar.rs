//! Colar linhas de uma planilha numa tabela de entrada: uma linha por linha, colunas separadas por tabulação (Excel) ou ponto e vírgula,
//! nas unidades que estão na tela.
use crate::formulario::{Coluna, Grade};
use fce_core::estacas::norm;
use serde_json::json;

pub struct Lido { pub linhas: Vec<Vec<String>>, pub aviso: String }

/// Lê `txt` para a tabela. O erro é o que mostrar à pessoa.
pub fn ler(txt: &str, g: &Grade) -> Result<Lido, String> {
    let spt = g.colunas.iter().map(|c| c.id.as_str()).eq(["z", "N", "solo"]);
    let (mut l, ruins) = if spt { sondagem(txt) } else { geral(txt, g) };
    if l.is_empty() { return Err("Não achei linhas para colar.".into()); }
    if l.len() < g.min { return Err(format!("A tabela precisa de pelo menos {} linhas.", g.min)); }
    let n = l.len();
    l.truncate(g.max);
    let mut aviso = if n == 1 { "1 linha lida".to_string() } else { format!("{n} linhas lidas") };
    if ruins > 0 { aviso += &if spt { format!("; {ruins} sem solo reconhecido, escolha na tabela") } else { if ruins == 1 { "; 1 opção não reconhecida, confira na tabela".into() } else { format!("; {ruins} opções não reconhecidas, confira na tabela") } }; }
    if n > g.max { aviso += &format!("; só cabem {}", g.max); }
    Ok(Lido { linhas: l, aviso: aviso + "." })
}

fn numero(t: &str) -> bool { let (i, f) = t.split_once(['.', ',']).unwrap_or((t, "0")); !i.is_empty() && !f.is_empty() && i.chars().chain(f.chars()).all(|c| c.is_ascii_digit()) }
fn celulas(l: &str) -> Option<Vec<String>> {
    let s = if l.contains('\t') { '\t' } else if l.contains(';') { ';' } else { return None };
    Some(l.split(s).map(|x| x.trim().to_string()).collect())
}

/// Sondagem: profundidade (opcional), N e solo. Solo por nome ou por código de 1 a 15.
fn sondagem(txt: &str) -> (Vec<Vec<String>>, usize) {
    let (mut o, mut ruins) = (vec![], 0);
    let ph = |t: &str| { let t = t.trim_start().to_uppercase(); t.starts_with("PH") || t.starts_with("PM") };
    for l in txt.lines().filter(|l| !l.trim().is_empty()) {
        if !l.contains(|c: char| c.is_ascii_digit()) && !ph(l) { continue; }   // cabeçalho
        let c = celulas(l).map(|mut c| { if c.last().is_some_and(|x| x.is_empty()) { c.pop(); } c }).unwrap_or_else(|| {
            let k: Vec<&str> = l.split_whitespace().collect();
            if k.len() >= 3 && numero(k[0]) && (numero(k[1]) || matches!(k[1].to_uppercase().as_str(), "PH" | "PM")) { vec![k[0].into(), k[1].into(), k[2..].join(" ")] } else { vec![k[0].into(), k[1..].join(" ")] }
        });
        let v = |i: usize| c.get(i).cloned().unwrap_or_default();
        let (z, n, solo) = if c.len() >= 3 { (v(0), v(1), v(2)) } else { (String::new(), v(0), v(1)) };
        let cod = fce_core::estacas::parseSolo(&json!(solo));
        if cod.is_none() { ruins += 1; }
        o.push(vec![if z.is_empty() { (o.len() + 1).to_string() } else { z }, n, cod.map_or(String::new(), |c| c.to_string())]);
    }
    (o, ruins)
}

/// Opção da lista que a célula quer dizer: o valor, o nome ou o começo dele, sem ligar para acento e maiúscula.
fn opcao(c: &Coluna, t: &str) -> Option<String> {
    let ops = c.lista.as_ref()?;
    if let Some(o) = ops.iter().find(|o| o.valor == t) { return Some(o.valor.clone()); }
    let limpo = |t: &str| norm(t).trim_end_matches('.').to_string();
    let t = limpo(t);
    if let Some(o) = ops.iter().find(|o| limpo(&o.rotulo) == t) { return Some(o.valor.clone()); }
    if t.len() < 3 { return None; }
    let mut q = ops.iter().filter(|o| { let r = limpo(&o.rotulo); r.starts_with(&t) || (r.len() >= 3 && t.starts_with(&r)) });
    let a = q.next()?;
    if q.next().is_some() { None } else { Some(a.valor.clone()) }
}

fn geral(txt: &str, g: &Grade) -> (Vec<Vec<String>>, usize) {
    let (mut o, mut ruins): (Vec<Vec<String>>, usize) = (vec![], 0);
    for (i, l) in txt.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let c = celulas(l).unwrap_or_else(|| if g.colunas.len() == 1 { vec![l.trim().into()] } else { l.split_whitespace().map(String::from).collect() });
        let cel = |k: usize| c.get(k).map_or("", |s| s.as_str());
        let vale = |k: usize, q: &Coluna| if q.lista.is_some() { opcao(q, cel(k)).is_some() } else { crate::unid::parse_br(cel(k)).is_finite() };
        if i == 0 && !g.colunas.iter().enumerate().any(|(k, q)| vale(k, q)) { continue; }   // cabeçalho
        // o que faltar na linha vem da anterior ou do começo da tabela, como em "+ linha"
        let base = if g.nova_vazia { None } else { o.last().or(g.ini.first()).cloned() };
        let falta = |k: usize| base.as_ref().and_then(|b| b.get(k).cloned()).unwrap_or_default();
        let nova = g.colunas.iter().enumerate().map(|(k, q)| {
            if k >= c.len() { return falta(k); }
            if q.lista.is_none() { return cel(k).to_string(); }
            opcao(q, cel(k)).unwrap_or_else(|| { if !cel(k).is_empty() { ruins += 1; } falta(k) })
        }).collect();
        o.push(nova);
    }
    (o, ruins)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::{formulario::Tipo, modulos};

    fn tabela(m: &str, id: &str) -> Grade {
        modulos::por_id(m).unwrap().formulario(false).campos().find_map(|c| match &c.tipo { Tipo::Grade(g) if c.id == id => Some(g.clone()), _ => None }).unwrap()
    }
    fn junta(l: &Lido) -> String { l.linhas.iter().map(|l| l.join("|")).collect::<Vec<_>>().join("/") }

    #[test]
    fn sondagem_da_planilha() {
        let g = tabela("est", "spt1");
        let l = ler("Prof\tN\tSolo\r\n1\t3/15 – 4/15 – 5/15\tAreia\r\n2\tPH\tArgila siltosa\r\n3\t12\tpedra\r\n", &g).unwrap();
        let cod = |n: &str| fce_core::estacas::parseSolo(&json!(n)).unwrap();
        assert_eq!(junta(&l), format!("1|3/15 – 4/15 – 5/15|{}/2|PH|{}/3|12|", cod("Areia"), cod("Argila siltosa")));
        assert!(l.aviso.contains("3 linhas lidas; 1 sem solo"), "{}", l.aviso);
        // sem profundidade; separado por espaço; por código
        assert_eq!(junta(&ler("8;1\n9;Areia\n", &g).unwrap()), format!("1|8|1/2|9|{}", cod("Areia")));
        assert_eq!(junta(&ler("1 8 Argila siltosa\n2,5 PM 3", &g).unwrap()), format!("1|8|{}/2,5|PM|3", cod("Argila siltosa")));
        let l = ler(&"5;1\n".repeat(80), &g).unwrap();
        assert!(l.linhas.len() == 60 && l.aviso.contains("só cabem 60"));
        assert!(ler("Prof;N;Solo\n", &g).is_err() && ler(" \n", &g).is_err());
    }

    #[test]
    fn outras_tabelas() {
        let g = tabela("pil", "lances");
        // cabeçalho pulado; linha curta completa com a anterior
        let l = ler("nome\tseção\thx\thy\nTérreo\tRetangular\t20\t40\n1º\tCircular\t30", &g).unwrap();
        assert_eq!(l.linhas.len(), 2);
        assert!(l.linhas[0][..4] == ["Térreo", "R", "20", "40"].map(String::from), "{:?}", l.linhas);
        assert!(l.linhas[1][1] == "C" && l.linhas[1][3] == "40" && l.linhas[1].len() == g.colunas.len(), "{:?}", l.linhas);
        let l = ler("Térreo;xyz;20;40", &g).unwrap();
        assert!(l.aviso.contains("1 opção") && l.linhas[0][1] == g.ini[0][1], "{}", l.aviso);
        let g = tabela("blo", "coords");
        assert_eq!(junta(&ler("x\ty\n-60\t0\n60,5\t10", &g).unwrap()), "-60|0/60,5|10");
    }
}
