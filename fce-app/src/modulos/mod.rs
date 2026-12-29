//! Módulos de cálculo com interface própria: formulário, cálculo e relatório (cartões, verificações e desenhos).
use crate::doc::{Bloco, Tom, Uso};
use crate::formulario::{Formulario, Tipo, Valores};

pub mod cisalhamento;
pub mod blocos;
pub mod composta;
pub mod empuxo;
pub mod estacas;
pub mod continua;
pub mod flechas;
pub mod flexao;
pub mod fundacao;
pub mod lajes;
pub mod dicionario;
pub mod pilares;
pub mod projeto;
pub mod pun;
pub mod sapatas;
pub mod vigas;

/// Resultado de um módulo: o que a janela mostra e o que se copia.
#[derive(Default)]
pub struct Resultado {
    /// Aba "Resultado".
    pub blocos: Vec<Bloco>,
    /// Quanto de cada limite está em uso, do maior para o menor (coluna do resultado).
    pub usos: Vec<Uso>,
    /// Título das barras, quando não são de uso do limite.
    pub titulo_usos: &'static str,
    /// O que só a coluna do resultado mostra, antes das barras.
    pub lado: Vec<Bloco>,
    /// Linha marcada, contada em todas as tabelas do resultado.
    pub marcada: Option<usize>,
    /// Frase do pé da janela, no lugar da de conferência.
    pub rodape: String,
    /// Aba "Memória de cálculo" (texto monoespaçado), em kN. Para mostrar, use `memoria_em`.
    pub memoria: String,
    /// A memória já em kgf, quando converter o texto não basta (tabela com a unidade só no título).
    pub memoria_kgf: Option<String>,
    /// Aba "Base normativa".
    pub base: Vec<Bloco>,
    /// Resultado bruto do motor (para "Copiar JSON").
    pub json: serde_json::Value,
    /// Entrada do motor, para a vista 3D; nula onde não há vista (ou dado).
    pub entrada: serde_json::Value,
    /// Entrada inválida: o motor recusou.
    pub recusado: bool,
}

impl Resultado {
    /// Memória de cálculo na unidade da tela.
    pub fn memoria_em(&self, kgf: bool) -> String {
        crate::unid::converter_texto(self.memoria_kgf.as_ref().filter(|_| kgf).unwrap_or(&self.memoria), kgf)
    }
}

pub trait Modulo {
    fn id(&self) -> &'static str;
    fn titulo(&self) -> &'static str;
    /// Grupo na barra de cima (Vigas, Lajes, Pilares, Fundações, Empuxo).
    fn grupo(&self) -> &'static str;
    /// Formulário (no modo kgf os rótulos de classe de concreto mudam).
    fn formulario(&self, kgf: bool) -> Formulario;
    fn calcular(&self, v: &Valores) -> Resultado;
    /// No modo kgf, o relatório é convertido na hora de desenhar. Falso quando o módulo já entrega os textos na unidade certa.
    fn converte(&self) -> bool { true }
    /// Conta avulsa do grupo (seção isolada, flecha avulsa): a janela junta as avulsas de um grupo num só botão.
    fn avulsa(&self) -> bool { false }
    /// Uma linha entrou na tabela `id` no lugar `r` (ou, com `entrou` falso, saiu dele): acerta o que depende dela.
    fn linha_mudou(&self, _v: &mut Valores, _id: &str, _r: usize, _entrou: bool) {}
    /// As linhas da tabela `id` foram trocadas de uma vez (coladas da planilha).
    fn tabela_trocada(&self, _v: &mut Valores, _id: &str) {}
    /// Tabela cuja linha escolhida aparece marcada no desenho e nas tabelas do resultado, com o prefixo dela.
    fn grade_do_desenho(&self) -> Option<(&'static str, &'static str)> { None }
    /// A linha `r` da tabela `id` foi escolhida na janela. Verdadeiro se o resultado depende da escolha, que aí vale para todas as tabelas
    /// de mesmo tamanho.
    fn linha_escolhida(&self, _v: &mut Valores, _id: &str, _r: usize) -> bool { false }
    /// Linha escolhida que já está nos valores.
    fn linha_guardada(&self, _v: &Valores, _id: &str) -> usize { 0 }
    /// As linhas das tabelas do resultado podem ser escolhidas?
    fn resultado_escolhe(&self) -> bool { false }
    /// A linha `r` (contada em todas as tabelas) do resultado foi escolhida. Falso se ela não serve para isso.
    fn resultado_escolhido(&self, _v: &mut Valores, _r: usize) -> bool { false }
    /// Nomes das abas do resultado; em branco, a aba não aparece.
    fn abas(&self) -> [&'static str; 4] { ["Resultado", "Vista 3D", "Memória", "Norma"] }
}

/// Frase do pé da janela.
pub const RODAPE: &str = "Ferramenta de conferência. O resultado precisa da verificação do engenheiro responsável.";

/// Todos os módulos que já têm interface própria, na ordem das abas.
pub fn todos() -> Vec<Box<dyn Modulo>> {
    vec![Box::new(vigas::Viga), Box::new(flexao::Flexao), Box::new(composta::Composta), Box::new(cisalhamento::Cisalhamento), Box::new(flechas::FlechaViga), Box::new(continua::Continua), Box::new(lajes::Lajes), Box::new(flechas::FlechaLaje), Box::new(pun::Puncao), Box::new(pilares::Pilares), Box::new(sapatas::Sapatas), Box::new(blocos::Blocos), Box::new(estacas::Estacas), Box::new(empuxo::Empuxo), Box::new(projeto::Projeto), Box::new(dicionario::Dicionario)]
}

pub fn por_id(id: &str) -> Option<Box<dyn Modulo>> { todos().into_iter().find(|m| m.id() == id) }

/// Calcula o módulo, com a conferência do que foi digitado. Letra onde vai número é recusada aqui: num campo opcional ela viraria o valor
/// padrão sem ninguém ver. E quando o motor nem consegue ler a entrada, a recusa diz quais campos estão vazios.
pub fn calcular(m: &dyn Modulo, v: &Valores) -> Resultado {
    if ["proj", "dic"].contains(&m.id()) { return m.calcular(v); }
    let f = m.formulario(v.kgf);
    let letras = campos_com_defeito(&f, v, false);
    if !letras.is_empty() { return erros(&letras); }
    let r = m.calcular(v);
    let cru = |t: &str| t.starts_with("argumento ") || t.contains("invalid type");
    if !r.recusado || !r.blocos.iter().any(|b| matches!(b, Bloco::Checks(l) if l.iter().any(|c| cru(&c.texto)))) { return r; }
    let l = campos_com_defeito(&f, v, true);
    if l.is_empty() { erros(&["Há um campo vazio ou que não é número.".to_string()]) } else { erros(&l) }
}

/// Campos numéricos à mostra com texto ilegível. Com `tudo`, também os que estão em branco (só onde o formulário começa preenchido: os outros
/// são opcionais) e as colunas sem unidade, que podem aceitar texto (o "PH" da sondagem). Campo que começa com um texto ("P1") é nome.
fn campos_com_defeito(f: &Formulario, v: &Valores, tudo: bool) -> Vec<String> {
    let numero = |t: &str| crate::unid::parse_br(t).is_finite();
    let defeito = |t: &str, comeca_cheio: bool| match t.trim() {
        "" => (tudo && comeca_cheio).then(|| "está vazio".to_string()),
        t => (!numero(t)).then(|| format!("\"{t}\" não é um número")),
    };
    let mut o = Vec::new();
    for c in f.secoes.iter().filter(|s| v.secao_visivel(s)).flat_map(|s| &s.campos).filter(|c| v.visivel(c)) {
        match &c.tipo {
            Tipo::Num { .. } if c.padrao.is_empty() || numero(&c.padrao) => o.extend(defeito(v.txt(&c.id), !c.padrao.is_empty()).map(|d| format!("{}: {d}.", c.rotulo))),
            Tipo::Grade(g) => for (k, co) in g.colunas.iter().enumerate() {
                let ini = || g.ini.iter().filter_map(|l| l.get(k)).filter(|t| !t.is_empty());
                if co.lista.is_some() || co.unid.is_none() && !(tudo && ini().any(|t| numero(t))) { continue; }
                let linha = if g.linha.is_empty() { "Linha" } else { &g.linha };
                for r in 0..v.linhas(&c.id) {
                    o.extend(defeito(v.cel(&c.id, r, k), ini().next().is_some()).map(|d| format!("{linha} {}, {}: {d}.", r + 1, co.rotulo)));
                }
            },
            _ => {}
        }
    }
    o
}

/// Valores de um caso salvo, passados para os campos da versão atual.
pub fn caso_atual(id: &str, mut valores: serde_json::Value) -> serde_json::Value {
    match id {
        "laj" => lajes::ajustar_caso(&mut valores),
        "pil" => pilares::ajustar_caso(&mut valores),
        "emp" => empuxo::ajustar_caso(&mut valores),
        "sap" | "blo" | "est" => fundacao::ajustar_caso(id, &mut valores),
        _ => {}
    }
    valores
}

/// Resultado para entrada recusada.
pub fn erros(lista: &[String]) -> Resultado {
    Resultado {
        blocos: vec![
            Bloco::Status { chips: vec![crate::doc::chip(Tom::Ruim, "Dados inválidos")], texto: "Corrija os campos para ver o resultado.".into() },
            Bloco::Checks(lista.iter().map(|e| crate::doc::check(Tom::Ruim, e.clone())).collect()),
        ],
        recusado: true,
        ..Default::default()
    }
}

/// Textos fixos: a base normativa de cada módulo e as fórmulas da memória. `docs/CONFERENCIA.md` sai daqui (`cargo run -p ferramentas -- docs`).
pub fn textos() -> &'static serde_json::Value {
    static T: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    T.get_or_init(|| serde_json::from_str(include_str!("../../textos.json")).unwrap_or_default())
}

/// Aba "Base normativa e premissas": tabela de parâmetros com a situação de cada um + a legenda padrão.
pub fn base_normativa(chave: &str, notas: &[&str], incendio: Option<&str>) -> Vec<Bloco> {
    use crate::doc::{col, Tabela};
    let mut v = Vec::new();
    let t = textos();
    let lista = |k: &str| t["normaBase"][k].as_array().into_iter().flatten();
    // a linha do núcleo comum marcada com `tambem` aparece junto com as do módulo
    let linhas = lista(chave).chain(lista("nucleo").filter(|b| b["tambem"] == chave)).map(|b| vec![format!("{} — {}", js(b, "par"), js(b, "item")), pilula_status(&js(b, "status"))]).collect();
    v.push(Bloco::Titulo("Base normativa e o que foi conferido".into()));
    v.push(Bloco::Tabela(Tabela { cab: vec![col("Parâmetro e item da norma", None, false), col("Situação", None, false)], linhas }));
    v.push(Bloco::Nota("Conferido: lido no texto da norma ou da fonte indicada (ou recalculado de forma independente). A confirmar: método, coeficiente ou extensão cuja fonte ainda não foi conferida; confira antes de adotar. As demais situações (modelo, premissa, simplificação, escopo) são escolhas do programa, não exigências de norma.".into()));
    for n in notas { v.push(Bloco::Nota((*n).into())); }
    if let Some(mod_) = incendio {
        let linhas: Vec<Vec<String>> = t["normaBaseInc"].as_array().map(|a| a.iter().filter(|b| { let m = b["mod"].as_str().unwrap_or(""); m == mod_ || m == "*" }).map(|b| {
            let g = |k: &str| b.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            vec![format!("{} — {}", g("par"), g("item")), pilula_status(&g("status"))]
        }).collect()).unwrap_or_default();
        v.push(Bloco::Titulo("Base normativa e premissas da situação de incêndio".into()));
        v.push(Bloco::Tabela(Tabela { cab: vec![col("Parâmetro e item da norma", None, false), col("Situação", None, false)], linhas }));
    }
    v
}

/// Situação de um item da base normativa como pílula colorida (Conferido = verde, A confirmar = âmbar, demais = neutro).
pub fn pilula_status(s: &str) -> String {
    let l = s.to_lowercase();
    let tom = if l.starts_with("conferido") || l.starts_with("recalculado") { "ok" } else if l.starts_with("a confirmar") { "warn" } else { "info" };
    format!("@{tom} {s}")
}

/// Fórmulas utilizadas seguidas dos passos do cálculo.
pub fn memoria(chave_formulas: &str, passos: &[String]) -> String {
    let f = textos()["formulas"][chave_formulas].as_str().unwrap_or("");
    let p = passos.join("\n");
    if f.is_empty() { p } else { format!("{f}\n\n{p}") }
}

// ---------- auxiliares comuns aos módulos ----------

/// Uso do limite de cada verificação do motor, do maior para o menor. `curto` dá o nome da barra a partir do identificador (ou do nome,
/// nas que não têm); as de mesmo nome viram uma só, a pior. Sem nome curto, a verificação só aparece se não passar.
pub fn usos(verifs: &[serde_json::Value], curto: impl Fn(&str) -> Option<&'static str>) -> Vec<Uso> {
    const MAX: usize = 8;
    let mut l: Vec<Uso> = Vec::new();
    for x in verifs {
        let (id, nome) = (js(x, "id"), js(x, "nome"));
        let minimo = [js(x, "sentido"), js(x, "tipo")].iter().any(|s| s == ">=" || s == "min");
        let (v, lim) = (jn(x, "valor"), jn(x, "limite"));
        let uso = if minimo { lim / v } else { v / lim };
        let st = js(x, "status");
        let tom = if st == "Pendente" || jb(x, "pendente") { Tom::Aviso } else if st == "Revisar" || x["ok"] == false { Tom::Ruim } else { Tom::Ok };
        let nome = match curto(if id.is_empty() { &nome } else { &id }) {
            Some(n) => n.to_string(),
            None if tom == Tom::Ruim => nome.split([':', '(', ',']).next().unwrap_or("").trim().to_string(),
            None => continue,
        };
        // limite zero ou valor que falta: a porcentagem não diz nada
        let texto = if uso.is_finite() && uso >= 0.0 { "" } else if tom == Tom::Ruim { "não passa" } else { continue };
        let u = Uso { nome, uso: if texto.is_empty() { uso } else { f64::MAX }, tom, texto: texto.into() };
        match l.iter_mut().find(|y| y.nome == u.nome) {
            Some(y) => { let tom = if y.tom == Tom::Ruim || u.tom == Tom::Ruim { Tom::Ruim } else if y.tom == Tom::Aviso { y.tom } else { u.tom }; if u.uso > y.uso { *y = u; } y.tom = tom; }
            None => l.push(u),
        }
    }
    l.sort_by(|a, b| b.uso.total_cmp(&a.uso));
    let mut k = 0;
    l.retain(|u| { k += 1; k <= MAX || u.tom == Tom::Ruim });
    l
}

/// Tabela das verificações do motor. `casas` dá as decimais a partir do identificador e da unidade.
pub fn tabela_verificacoes(verifs: &[serde_json::Value], kgf: bool, casas: impl Fn(&str, &str) -> usize) -> Bloco {
    use crate::doc::{col, Tabela};
    let linhas = verifs.iter().map(|x| {
        let un = if x["unidade"].is_string() { js(x, "unidade") } else { js(x, "unid") };
        let c = casas(&js(x, "id"), &un);
        let val = |k: &str| if jtem(x, k) { crate::unid::converter_texto(format!("{} {}", fm(jn(x, k), c), if un == "-" { "" } else { &un }).trim_end(), kgf) } else { "—".into() };
        let minimo = [js(x, "sentido"), js(x, "tipo")].iter().any(|s| s == ">=" || s == "min");
        // o que vem depois dos dois pontos repete o limite, que tem coluna própria
        let nome = js(x, "nome");
        vec![format!("{} ({})", nome.split(':').next().unwrap_or(""), js(x, "item")), val("valor"), format!("{} {}", if minimo { "≥" } else { "≤" }, val("limite")),
             if js(x, "status") == "Pendente" || jb(x, "pendente") { "@warn Conferir" } else if js(x, "status") == "Revisar" || x["ok"] == false { "@bad Não atende" } else { "@ok Atende" }.into()]
    }).collect();
    Bloco::Tabela(Tabela { cab: vec![col("Verificação", None, false), col("Valor", None, true), col("Limite", None, true), col("Situação", None, false)], linhas })
}

/// "A, B e C".
pub fn e_mais(l: &[&str]) -> String { match l { [] => String::new(), [a] => a.to_string(), [ini @ .., u] => format!("{} e {u}", ini.join(", ")) } }

// resumos das seções fechadas

/// Número de linhas da tabela, ou `nada`.
pub fn contagem(v: &Valores, id: &str, nada: &str) -> String { match v.linhas(id) { 0 => nada.into(), n => n.to_string() } }
/// Concreto, aço e, se houver no formulário, classe de agressividade.
pub fn materiais(v: &Valores) -> String {
    let caa = match v.txt("caa") { "1" => ", I", "2" => ", II", "3" => ", III", "4" => ", IV", t if t.starts_with('I') => &format!(", {t}"), _ => "" };
    format!("C{}, CA-{}{caa}", v.txt("fck"), v.txt("fyk").get(..2).unwrap_or(""))
}
/// TRRF escolhido.
pub fn incendio(v: &Valores) -> String { match v.txt("trrf") { "" | "0" => "não verificar".into(), t => format!("{t} min") } }
/// O número digitado com a unidade do modo atual.
pub fn com_unidade(v: &Valores, id: &str, unid: &str) -> String { format!("{} {}", v.txt(id).trim(), crate::unid::rotulo(unid, v.kgf)) }
/// Permanente e variável numa linha só.
pub fn par_gq(v: &Valores, g: &str, q: &str, rot: [&str; 2], unid: &str) -> String { format!("{} {} e {} {}", rot[0], v.txt(g).trim(), rot[1], com_unidade(v, q, unid)) }

/// Número de um campo do JSON do motor (NaN se faltar).
pub fn jn(v: &serde_json::Value, k: &str) -> f64 { v.get(k).and_then(|x| x.as_f64()).unwrap_or(f64::NAN) }
/// Booleano de um campo do JSON (falso se faltar).
pub fn jb(v: &serde_json::Value, k: &str) -> bool { v.get(k).and_then(|x| x.as_bool()).unwrap_or(false) }
/// Texto de um campo do JSON ("" se faltar).
pub fn js(v: &serde_json::Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }
/// Lista de textos de um campo do JSON.
pub fn jlista(v: &serde_json::Value, k: &str) -> Vec<String> {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}
/// Campo opcional: existe e não é nulo.
pub fn jtem(v: &serde_json::Value, k: &str) -> bool { v.get(k).map(|x| !x.is_null()).unwrap_or(false) }
/// Formata com vírgula decimal e "—" para valor não finito.
pub fn fm(x: f64, d: usize) -> String { if x.is_finite() { crate::unid::fmt_br(x, d) } else { "—".to_string() } }
/// O texto do campo está em branco?
pub fn vazio(v: &Valores, id: &str) -> bool { v.txt(id).trim().is_empty() }
/// Opções de classe de concreto C20…C90; no modo kgf a resistência aparece em kgf/cm².
pub fn opcoes_fck(kgf: bool) -> Vec<crate::formulario::Opcao> {
    const FCK: [u32; 15] = [20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90];
    FCK.iter().map(|&x| {
        let r = if kgf { format!("C{x} · {} kgf/cm²", crate::unid::fmt_br(x as f64 * crate::unid::KGFCM2_MPA, 0)) } else { format!("C{x} · {x} MPa") };
        crate::formulario::op(&x.to_string(), &r)
    }).collect()
}
/// Opção de aço (resistência característica ao escoamento) com rótulo em MPa ou kgf/cm².
pub fn opcao_aco(nome: &str, fyk: u32, kgf: bool) -> crate::formulario::Opcao {
    let r = if kgf { format!("{nome} · {} kgf/cm²", crate::unid::fmt_br(fyk as f64 * crate::unid::KGFCM2_MPA, 0)) } else { format!("{nome} · {fyk} MPa") };
    crate::formulario::op(&fyk.to_string(), &r)
}
/// Lista de erros do motor (`erros`) ou mensagem padrão.
pub fn erros_do_motor(r: &serde_json::Value) -> Vec<String> {
    let l = jlista(r, "erros");
    if l.is_empty() { vec!["Dados inválidos.".to_string()] } else { l }
}
