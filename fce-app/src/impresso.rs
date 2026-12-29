//! Relatório em PDF: identificação, dados de entrada, resultado com os desenhos, memória de cálculo e base normativa, em folhas A4.
//! Na aba Projeto, o resumo e depois cada elemento, com os dados e o resultado do módulo dele.
use crate::doc::{self, col, paginas, texto_svg, Bloco, Parte, Tabela};
use crate::formulario::{Formulario, Tipo, Valores};
use crate::fontes::{fontes, quebrar};
use crate::modulos::{self, js, Modulo, Resultado};
use crate::{pdf, projeto as pj, unid};

/// Folha em pixels, na proporção da A4, e a margem.
const FOLHA: [f64; 2] = [820.0, 1159.7];
const MARGEM: f64 = 48.0;

/// O que a pessoa escolhe antes de gerar.
#[derive(Clone, Debug)]
pub struct Opcoes { pub obra: String, pub elemento: String, pub responsavel: String, pub dados: bool, pub memoria: bool, pub base: bool, pub abrir: bool }
impl Default for Opcoes { fn default() -> Self { Opcoes { obra: String::new(), elemento: String::new(), responsavel: String::new(), dados: true, memoria: true, base: true, abrir: true } } }

fn arquivo() -> Option<std::path::PathBuf> { std::env::current_exe().ok().map(|p| p.with_file_name("fce-relatorio.json")) }
impl Opcoes {
    fn de_json(t: &str) -> Opcoes {
        let j: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
        let s = |k: &str| j[k].as_str().unwrap_or("").to_string();
        let b = |k: &str| j[k].as_bool().unwrap_or(true);
        Opcoes { obra: s("obra"), elemento: String::new(), responsavel: s("responsavel"), dados: b("dados"), memoria: b("memoria"), base: b("base"), abrir: b("abrir") }
    }
    /// As últimas escolhas, num arquivo ao lado do programa. O elemento muda a cada relatório e não é guardado.
    pub fn ler() -> Opcoes { Opcoes::de_json(&arquivo().and_then(|a| std::fs::read_to_string(a).ok()).unwrap_or_default()) }
    fn para_json(&self) -> String { serde_json::json!({ "obra": self.obra, "responsavel": self.responsavel, "dados": self.dados, "memoria": self.memoria, "base": self.base, "abrir": self.abrir }).to_string() }
    pub fn gravar(&self) -> bool { arquivo().is_some_and(|a| std::fs::write(a, self.para_json()).is_ok()) }
}

/// Nome sugerido: FCE_modulo_elemento_ano-mes-dia.pdf, sem acento nem sinal.
pub fn nome_arquivo(m: &dyn Modulo, op: &Opcoes) -> String {
    let semacento = |c: char| match c { 'á' | 'à' | 'â' | 'ã' => 'a', 'é' | 'ê' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', 'Á' | 'À' | 'Â' | 'Ã' => 'A', 'É' | 'Ê' => 'E', 'Í' => 'I', 'Ó' | 'Ô' | 'Õ' => 'O', 'Ú' => 'U', 'Ç' => 'C', c if c.is_ascii_alphanumeric() => c, _ => ' ' };
    let quem = if m.id() == "proj" { &op.obra } else { &op.elemento };
    let t: String = format!("{} {quem}", m.titulo()).chars().map(semacento).collect();
    let d = agora();
    format!("FCE_{}_{}-{}-{}.pdf", t.split_whitespace().collect::<Vec<_>>().join("-"), &d[6..10], &d[3..5], &d[..2])
}

/// Data e hora locais: dia/mês/ano hora:minuto.
#[cfg(windows)]
pub fn agora() -> String {
    #[repr(C)]
    #[derive(Default)]
    struct Hora { ano: u16, mes: u16, semana: u16, dia: u16, hora: u16, min: u16, seg: u16, ms: u16 }
    #[link(name = "kernel32")]
    extern "system" { fn GetLocalTime(h: *mut Hora); }
    let mut h = Hora::default();
    // SAFETY: a estrutura tem o leiaute de SYSTEMTIME, e a função só escreve nela.
    unsafe { GetLocalTime(&mut h) };
    format!("{:02}/{:02}/{} {:02}:{:02}", h.dia, h.mes, h.ano, h.hora, h.min)
}
/// Fora do Windows, só para desenvolvimento: hora UTC.
#[cfg(not(windows))]
pub fn agora() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // dias desde 1970 para o calendário gregoriano
    let z = (s / 86400) as i64 + 719468; let era = z / 146097; let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{d:02}/{m:02}/{} {:02}:{:02} UTC", yoe + era * 400 + i64::from(m <= 2), s / 3600 % 24, s / 60 % 60)
}

/// Os campos visíveis do formulário, como estão na tela.
fn dados(f: &Formulario, v: &Valores) -> Vec<Bloco> {
    let ou = |t: &str| if t.trim().is_empty() { "—".to_string() } else { t.trim().to_string() };
    let com_un = |r: &str, u: &Option<String>| match u { Some(u) if !u.is_empty() => format!("{r} ({})", unid::rotulo(u, v.kgf)), _ => r.to_string() };
    let rot = |l: &[crate::formulario::Opcao], x: &str| l.iter().find(|o| o.valor == x).map_or(ou(x), |o| o.rotulo.clone());
    let mut o = vec![];
    for s in f.secoes.iter().filter(|s| v.secao_visivel(s)) {
        let (mut pares, mut grades): (Vec<[String; 2]>, Vec<Bloco>) = (vec![], vec![]);
        for c in s.campos.iter().filter(|c| !c.id.starts_with('#') && v.visivel(c)) {
            let t = v.txt(&c.id);
            match &c.tipo {
                Tipo::Num { unid, .. } => pares.push([com_un(&c.rotulo, unid), ou(t)]),
                Tipo::Nota(_) | Tipo::Acoes(_) => {}
                Tipo::Lista(l) | Tipo::Escolha(l) => pares.push([c.rotulo.clone(), rot(l, t)]),
                Tipo::Alterna(l) => { let r = if !c.rotulo.is_empty() { &c.rotulo } else if pares.is_empty() { &s.titulo } else { "" }; pares.push([r.to_string(), rot(l, t)]) }
                Tipo::Marca => pares.push([c.rotulo.clone(), if v.marcado(&c.id) { "sim" } else { "não" }.into()]),
                Tipo::Grade(g) => {
                    if v.linhas(&c.id) == 0 { continue; }
                    let linhas = (0..v.linhas(&c.id)).map(|i| std::iter::once(format!("{}", i + 1)).chain(g.colunas.iter().enumerate().map(|(k, q)| match &q.lista { Some(l) => rot(l, v.cel(&c.id, i, k)), None => ou(v.cel(&c.id, i, k)) })).collect()).collect();
                    if !c.rotulo.is_empty() && c.rotulo != s.titulo { grades.push(Bloco::Nota(c.rotulo.clone())); }
                    grades.push(Bloco::Tabela(Tabela { cab: std::iter::once(col("nº", None, false)).chain(g.colunas.iter().enumerate().map(|(k, q)| (q, k)).map(|(q, k)| col(&com_un(&q.rotulo, &q.unid), None, q.lista.is_none() && (0..v.linhas(&c.id)).all(|i| v.cel(&c.id, i, k).trim().is_empty() || unid::parse_br(v.cel(&c.id, i, k)).is_finite())))).collect(), linhas }));
                }
            }
        }
        if pares.is_empty() && grades.is_empty() { continue; }
        o.push(Bloco::Titulo(s.titulo.clone()));
        if !pares.is_empty() {
            let cab = vec![col("", None, false); 4];
            o.push(Bloco::Tabela(Tabela { cab, linhas: pares.chunks(2).map(|p| p.iter().flat_map(|x| [x[0].clone(), format!("**{}", x[1])]).collect()).collect() }));
        }
        o.append(&mut grades);
    }
    o
}

struct Pedaco { titulo: String, dados: Vec<Bloco>, blocos: Vec<Bloco>, memoria: String, base: Vec<Bloco>, kgf: bool }
fn pedaco(m: &dyn Modulo, v: &Valores, r: &Resultado, titulo: String, kgf: bool) -> Pedaco {
    let mut v = v.clone(); v.mudar_modo(kgf);
    Pedaco { titulo, dados: dados(&m.formulario(kgf), &v), blocos: r.blocos.clone(), memoria: r.memoria_em(kgf && m.converte()), base: r.base.clone(), kgf: kgf && m.converte() }
}

/// O PDF do módulo com os valores dados e o resultado já calculado.
pub fn gerar(m: &dyn Modulo, v: &Valores, r: &Resultado, op: &Opcoes) -> Result<Vec<u8>, String> {
    let kgf = v.kgf;
    let mut obra = op.obra.clone();
    let mut l = vec![];
    if m.id() == "proj" {
        let p = modulos::projeto::ler(v);
        if obra.trim().is_empty() { obra = js(&p, "nome"); }
        l.push(Pedaco { titulo: String::new(), dados: vec![], blocos: r.blocos.clone(), memoria: String::new(), base: vec![], kgf: kgf && m.converte() });
        for (i, e) in pj::elementos(&p).iter().enumerate() {
            let (c, id) = (pj::calcular_elemento(e), js(e, "modulo"));
            let (Some(q), Some(v)) = (modulos::por_id(pj::aba_de(&id)), &c.valores) else { continue };
            l.push(pedaco(&*q, v, &c.res, format!("{}. {} {}", i + 1, pj::nome_modulo(&id), js(e, "nome")), kgf));
        }
    } else { l.push(pedaco(m, v, r, String::new(), kgf)); }

    let mut partes = vec![];
    for (i, q) in l.iter().enumerate() {
        if i > 0 { partes.push(Parte::NovaPagina); }
        if !q.titulo.is_empty() { partes.push(Parte::Secao(q.titulo.clone())); }
        // só o Dicionário não tem dados nem memória do que se calcula
        let so_lista = m.id() == "dic";
        if op.dados && !q.dados.is_empty() && !so_lista { partes.push(Parte::Secao("Dados de entrada".into())); partes.push(Parte::Blocos(&q.dados, false)); }
        if !so_lista { partes.push(Parte::Secao("Resultado".into())); }
        partes.push(Parte::Blocos(&q.blocos, q.kgf));
        if op.memoria && !q.memoria.trim().is_empty() && !so_lista { partes.push(Parte::Secao("Memória de cálculo".into())); partes.push(Parte::Memoria(&q.memoria)); }
        if op.base && !q.base.is_empty() && !so_lista && m.id() != "proj" { partes.push(Parte::Secao("Base normativa".into())); partes.push(Parte::Blocos(&q.base, q.kgf)); }
    }

    // o Projeto já junta a base de cada módulo uma vez só: vai no fim, depois dos elementos
    if op.base && m.id() == "proj" && !r.base.is_empty() { partes.push(Parte::NovaPagina); partes.push(Parte::Secao("Base normativa".into())); partes.push(Parte::Blocos(&r.base, kgf && m.converte())); }

    let (larg, quando) = (FOLHA[0] - 2.0 * MARGEM, agora());
    let titulo = if m.grupo() == m.titulo() { m.titulo().to_string() } else { format!("{} · {}", m.grupo(), m.titulo()) };
    let mut id = vec![("Obra / projeto", obra.as_str()), ("Elemento", op.elemento.as_str()), ("Responsável", op.responsavel.as_str()), ("Data", quando.as_str())];
    if m.id() == "proj" { id.remove(1); }
    let (cab, inicio) = cabecalho(&titulo, &id, larg);
    folhas(&partes, &cab, inicio, &format!("FCE · {titulo}{}", if op.elemento.trim().is_empty() { String::new() } else { format!(" · {}", op.elemento.trim()) }))
}

/// Documento só de texto e tabelas (o manual), com o título no alto da primeira página.
pub fn documento(titulo: &str, partes: &[Parte]) -> Result<Vec<u8>, String> {
    let cab = texto_svg(0.0, 28.0, &format!("{titulo} {}", crate::VERSAO), 26.0, doc::INK, false, true, "start");
    folhas(partes, &cab, 50.0, &format!("{titulo} {}", crate::VERSAO))
}

/// Monta as folhas A4: cabeçalho na primeira, e no pé de todas o aviso e o número da página.
fn folhas(partes: &[Parte], cab: &str, inicio: f64, nome: &str) -> Result<Vec<u8>, String> {
    let larg = FOLHA[0] - 2.0 * MARGEM;
    let corpo = paginas(partes, larg, FOLHA[1] - 2.0 * MARGEM - 24.0, inicio);
    let nota = format!("FCE {} · Ferramenta de conferência: o engenheiro responsável deve verificar os resultados.", crate::VERSAO);
    let total = corpo.len();
    let svgs: Vec<String> = corpo.iter().enumerate().map(|(i, c)| {
        let y = FOLHA[1] - MARGEM + 8.0;
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">{2}<g transform=\"translate({MARGEM} {MARGEM})\">{3}{c}</g><path d=\"M{MARGEM} {4:.1}h{larg}\" stroke=\"{5}\"/>{6}{7}</svg>",
            FOLHA[0], FOLHA[1], doc::estilos(), if i == 0 { cab } else { "" }, y - 16.0, doc::LINE,
            texto_svg(MARGEM, y, &nota, 10.5, doc::MUTED, false, false, "start"), texto_svg(FOLHA[0] - MARGEM, y, &format!("{} de {total}", i + 1), 10.5, doc::MUTED, false, false, "end"))
    }).collect();
    pdf::montar(&svgs, nome)
}

fn cabecalho(titulo: &str, id: &[(&str, &str)], larg: f64) -> (String, f64) {
    let mut o = texto_svg(0.0, 12.0, &format!("FCE {}", crate::VERSAO), 12.0, doc::MUTED, false, false, "start");
    o += &texto_svg(0.0, 38.0, titulo, 23.0, doc::INK, false, true, "start");
    let lw = larg / id.len() as f64;
    let linhas: Vec<Vec<String>> = id.iter().map(|x| quebrar(&fontes().ui, if x.1.trim().is_empty() { "—" } else { x.1.trim() }, 13.0, lw - 20.0)).collect();
    let h = 28.0 + 17.0 * linhas.iter().map(Vec::len).max().unwrap_or(1) as f64;
    o += &format!("<rect x=\"0\" y=\"54\" width=\"{larg}\" height=\"{h}\" rx=\"6\" fill=\"none\" stroke=\"{}\"/>", doc::LINE);
    for (i, ((r, _), l)) in id.iter().zip(&linhas).enumerate() {
        let x = i as f64 * lw;
        if i > 0 { o += &format!("<path d=\"M{x:.1} 54v{h}\" stroke=\"{}\"/>", doc::LINE); }
        o += &texto_svg(x + 10.0, 70.0, r, 10.5, doc::MUTED, false, false, "start");
        for (k, t) in l.iter().enumerate() { o += &texto_svg(x + 10.0, 87.0 + k as f64 * 17.0, t, 13.0, doc::INK, false, false, "start"); }
    }
    (o, 54.0 + h + 18.0)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn opcoes_e_nome() {
        let o = Opcoes { obra: "Casa \"A\"".into(), responsavel: "Eng.".into(), memoria: false, ..Default::default() };
        let l = Opcoes::de_json(&o.para_json());
        assert!(l.obra == o.obra && l.responsavel == o.responsavel && !l.memoria && l.base && Opcoes::de_json("estragado").dados);
        let n = nome_arquivo(&*modulos::por_id("lfl").unwrap(), &Opcoes { elemento: "Térreo / L1".into(), ..o });
        assert!(n.starts_with("FCE_") && n.contains("_20") && n.contains("Terreo-L1") && n.ends_with(".pdf") && n.is_ascii() && !n.contains('/'), "{n}");
    }

    /// Todo módulo gera PDF nas duas unidades: a tabela de objetos aponta para os lugares certos e nenhuma letra cai fora da folha.
    #[test]
    fn todos_os_modulos() {
        for kgf in [false, true] {
            for m in modulos::todos() {
                if m.id() == "proj" && kgf { continue; }
                let mut v = Valores::novo(&m.formulario(kgf), kgf);
                if m.id() == "proj" { v.definir(modulos::projeto::DADOS, &pj::exemplo().to_string()); }
                let r = m.calcular(&v);
                let p = gerar(&*m, &v, &r, &Opcoes::default()).unwrap();
                let t = String::from_utf8_lossy(&p[..9]); assert!(t.starts_with("%PDF-1.5"));
                let x: usize = std::str::from_utf8(&p[p.len() - 20..]).ok().and_then(|f| f.split_whitespace().rev().nth(1)?.parse().ok()).unwrap();
                assert!(p[x..].starts_with(b"xref\n"));
                let tab = std::str::from_utf8(&p[x..]).unwrap();
                for (i, l) in tab.lines().filter(|l| l.ends_with(" 00000 n ")).enumerate() {
                    let a: usize = l[..10].parse().unwrap();
                    assert!(p[a..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "{} objeto {}", m.id(), i + 1);
                }
            }
        }
    }
}
