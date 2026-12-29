//! Dicionário técnico: busca nos verbetes de `dicionario.json`, com filtro por módulo e categoria, e as referências do programa. Não há cálculo.
use super::{pilula_status, Modulo, Resultado};
use crate::doc::{col, Bloco, Tabela};
use crate::formulario::*;
use serde_json::Value;

pub struct Dicionario;

/// Verbetes, categorias, medidas e referências (`dicionario.json`).
pub fn dados() -> &'static Value {
    static D: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../../dicionario.json")).unwrap_or_default())
}
fn linhas(k: &str) -> impl Iterator<Item = Vec<&'static str>> { dados()[k].as_array().into_iter().flatten().map(|l| l.as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("")).collect()) }

/// Tira as marcas de índice e expoente: "b_{w}" vira "bw".
pub fn limpo(s: &str) -> String {
    let mut o = String::new();
    let mut dentro = false;
    let mut c = s.chars().peekable();
    while let Some(x) = c.next() {
        if (x == '_' || x == '^') && c.peek() == Some(&'{') { c.next(); dentro = true; } else if x == '}' && dentro { dentro = false; } else { o.push(x); }
    }
    o
}
/// Sem marcas, acentos nem maiúsculas, para a busca.
fn norma(s: &str) -> String {
    limpo(s).to_lowercase().chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', _ => c }).collect()
}

/// Verbetes em que todas as palavras da busca aparecem; `modulo` e `categoria` em branco não filtram.
pub fn filtrar(busca: &str, modulo: &str, categoria: &str) -> Vec<Vec<&'static str>> {
    let b = norma(busca);
    let q: Vec<&str> = b.split_whitespace().collect();
    linhas("termos").filter(|e| {
        (modulo.is_empty() || e[4].contains(modulo)) && (categoria.is_empty() || e[0] == categoria) && { let t = norma(&format!("{} {} {}", e[1], e[2], e[3])); q.iter().all(|p| t.contains(p)) }
    }).collect()
}

/// Categorias que não são de verbete.
const MEDIDAS: &str = "medidas";
/// Verbete ou unidade que a coluna da direita mostra.
const ESCOLHIDO: &str = "#verbete";

/// O que as tabelas mostram, na ordem delas.
fn mostrados(v: &Valores) -> Vec<Vec<&'static str>> {
    if v.txt("cat") == MEDIDAS { return linhas(MEDIDAS).collect(); }
    let r = filtrar(v.txt("busca").trim(), v.txt("modulo"), v.txt("cat"));
    linhas("categorias").flat_map(|c| r.iter().filter(|e| e[0] == c[0]).cloned().collect::<Vec<_>>()).collect()
}
/// O começo da definição, até a primeira pausa: o resto está ao lado.
fn curta(t: &str) -> String {
    let t = limpo(t);
    let mut fundo = 0;
    for (i, c) in t.char_indices() {
        match c {
            '(' => fundo += 1,
            ')' => fundo -= 1,
            ':' | ';' if fundo == 0 => return t[..i].to_string(),
            '.' if fundo == 0 && t[i + 1..].starts_with(' ') => return t[..i].to_string(),
            _ => {}
        }
    }
    t.trim_end_matches('.').to_string()
}

impl Modulo for Dicionario {
    fn id(&self) -> &'static str { "dic" }
    fn converte(&self) -> bool { false }
    fn titulo(&self) -> &'static str { "Dicionário" }
    fn grupo(&self) -> &'static str { "Dicionário" }
    fn abas(&self) -> [&'static str; 4] { ["Verbetes", "", "", "Referências"] }

    fn formulario(&self, _kgf: bool) -> Formulario {
        let pares = |k: &str| linhas(k).map(|l| op(l[0], l[1])).collect::<Vec<_>>();
        let mut m = vec![op("", "Todos os módulos")];
        m.extend(pares("modulos"));
        let mut c = vec![op("", "Todas")];
        c.extend(pares("categorias"));
        c.push(op(MEDIDAS, "Medidas e unidades"));
        Formulario { secoes: vec![
            secao("Buscar", vec![num("busca", "Palavras ou símbolo", None, ""), lista("modulo", "Módulo", m, "")], "Todas as palavras da busca precisam aparecer; acento e maiúscula não importam. A busca vale para a categoria escolhida."),
            secao("Categoria", vec![escolha("cat", c, "geo")], ""),
        ] }
    }

    fn resultado_escolhe(&self) -> bool { true }
    fn resultado_escolhido(&self, v: &mut Valores, r: usize) -> bool {
        let Some(e) = mostrados(v).get(r).cloned() else { return false };
        v.definir(ESCOLHIDO, &e.join("|"));
        true
    }

    fn calcular(&self, v: &Valores) -> Resultado {
        let (busca, medidas) = (v.txt("busca").trim(), v.txt("cat") == MEDIDAS);
        let l = mostrados(v);
        let marcada = l.iter().position(|e| e.join("|") == v.txt(ESCOLHIDO)).or(if l.is_empty() { None } else { Some(0) });
        let tabela = |cab: [&str; 3], linhas| Bloco::Tabela(Tabela { cab: cab.iter().map(|t| col(t, None, false)).collect(), linhas });
        let mut blocos = Vec::new();
        let rodape = if medidas { format!("{} unidades e conversões", l.len()) } else { format!("{} de {} verbetes{}", l.len(), linhas("termos").count(), if busca.is_empty() { String::new() } else { format!(" para \"{busca}\"") }) };
        let mut mem = format!("{rodape}\n\n");
        if medidas {
            for m in &l { mem += &format!("{} ({}): {} {}\n", m[0], m[1], m[2], m[3]); }
            blocos.push(tabela(["Unidade", "Nome", "Equivalência"], l.iter().map(|m| vec![format!("**{}", m[0]), m[1].into(), m[3].into()]).collect()));
        } else {
            for c in linhas("categorias") {
                let l: Vec<&Vec<&str>> = l.iter().filter(|e| e[0] == c[0]).collect();
                if l.is_empty() { continue; }
                mem += &format!("{}\n", c[1].to_uppercase());
                for e in &l { mem += &format!("  {}{}: {}\n", limpo(e[1]), if e[3].is_empty() { String::new() } else { format!(" ({})", e[3]) }, limpo(e[2])); }
                mem.push('\n');
                if v.txt("cat").is_empty() { blocos.push(Bloco::Titulo(c[1].into())); }
                blocos.push(tabela(["Símbolo", "O que é", "Unidade"], l.iter().map(|e| vec![format!("**{}", limpo(e[1])), curta(e[2]), e[3].to_string()]).collect()));
            }
            if l.is_empty() { blocos.push(Bloco::Nota("Nenhum verbete encontrado. Tente outra grafia (por exemplo \"fck\", \"estribo\", \"ψ2\") ou tire os filtros.".into())); }
        }
        let texto = |t: String| Bloco::Status { chips: vec![], texto: t };
        let lado = match marcada.map(|i| &l[i]) {
            None => vec![],
            Some(m) if medidas => vec![Bloco::Titulo(m[0].into()), texto(format!("{}. {}", m[1], m[2])), Bloco::Nota(m[3].into())],
            Some(e) => {
                let onde: Vec<&str> = linhas("modulos").filter(|m| e[4].contains(m[0])).map(|m| m[1]).collect();
                let mut b = vec![Bloco::Titulo(limpo(e[1])), texto(limpo(e[2]))];
                if !e[3].is_empty() { b.push(Bloco::Kpis(vec![crate::doc::kpi("Unidade", e[3], None, "")])); }
                if !onde.is_empty() { b.push(Bloco::Nota(format!("Aparece em {}.", super::e_mais(&onde)))); }
                b
            }
        };
        Resultado { blocos, lado, marcada, rodape, memoria: mem, base: referencias(), ..Default::default() }
    }
}

/// Normas e autores citados no programa, com o que foi conferido em cada um.
fn referencias() -> Vec<Bloco> {
    let grupo = |tipo: &str| Bloco::Tabela(Tabela { cab: vec![col("Referência", None, false), col("Onde aparece", None, false), col("Situação", None, false)],
        linhas: linhas("referencias").filter(|r| r[0] == tipo).map(|r| vec![format!("{} {}", r[1], r[4]).trim().to_string(), r[2].into(), pilula_status(r[3])]).collect() });
    vec![Bloco::Titulo("Normas".into()), grupo("norma"), Bloco::Titulo("Autores e métodos".into()), grupo("autor"),
        Bloco::Nota("Conferido: lido no texto indicado. A confirmar: texto ou valores ainda não conferidos. As definições dos verbetes seguem os símbolos das normas; o dicionário não entra em nenhum cálculo.".into())]
}
