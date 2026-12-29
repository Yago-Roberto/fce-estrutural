# Arquitetura

O FCE é um programa de janela para Windows, em 64 e 32 bits, escrito em Rust. Não usa navegador, internet nem instalador e roda em computador fraco.

## Pastas

| Pasta | O que é |
| --- | --- |
| `fce-core/` | Motores de cálculo. Só funções: recebem números e devolvem resultados, sem tela. |
| `fce-app/` | O programa: formulários, resultado, desenhos, vista 3D, DXF, PDF, projeto e dicionário. Gera a janela (`fce`) e a linha de comando (`fce-cli`). |
| `referencia/` | Vetores de referência dos testes. A origem está em [VALIDACAO.md](VALIDACAO.md). |
| `ferramentas/` | Tarefas do repositório: documentos gerados, ícone, manual em PDF e pacote. Não vai no pacote. |
| `scripts/` | Textos do pacote e a fotografia da janela na CI. |
| `docs/` | Manual, base normativa conferida e estes guias. |

## Compilar e testar

```
cargo build --release -p fce-app                 # só a linha de comando; não precisa de compilador de C++
cargo build --release -p fce-app --features gui  # com a janela: precisa de cmake e de um compilador de C++
cargo test --release                             # núcleo, desenhos, DXF, projeto, documentos em dia
FCE_AUTOTESTE=1 target/release/fce        # percorre todos os módulos na janela e termina com 0 se estiver tudo certo
cargo run -p ferramentas -- docs                 # regenera CONFERENCIA.md e REFERENCIAS.md
```

No Windows, o compilador de C++ vem com as "Ferramentas de Build do Visual Studio". O executável sai com o runtime do C embutido (`.cargo/config.toml` e a opção `static-msvcrt` do FLTK): não é preciso instalar o "Visual C++ Redistributable".

## Motores (`fce-core`)

| Arquivo | Assunto |
| --- | --- |
| `nucleo.rs` | Comum a todos: normas, concreto e aço, aderência e ancoragem, taxa mínima, cortante de laje, cobrimento, fissura, coeficientes e combinações, linha de verificação, quantitativo |
| `vigas.rs`, `vigas_local.rs` | Viga completa, furos e viga alavanca |
| `flexao.rs`, `composta.rs`, `cisalhamento.rs`, `continua.rs`, `flechas.rs` | Seção avulsa e flechas |
| `lajes.rs`, `czerny.rs`, `placa.rs`, `pun.rs` | Lajes, tabelas de Czerny, placa em elementos finitos e punção |
| `pilares.rs` | Pilares de vários lances |
| `sapatas.rs`, `blocos.rs`, `estacas.rs`, `fundacoes.rs` | Fundações e as ligações entre elas |
| `empuxo.rs` | Empuxo, estabilidade e armadura do muro em L |
| `normas_extra.rs` | Incêndio e número de furos de sondagem |
| `api.rs` | Chama qualquer função pelo nome, com JSON na entrada e na saída. A janela, a linha de comando e os testes usam só isto. |
| `js.rs` | Regras de número e texto dos arquivos (ausente, nulo, arredondamento) |

Unidades: kN, kPa e MPa sempre; o cabeçalho de cada arquivo diz as da entrada. A conversão para kgf é só da tela (`fce-app/src/unid.rs`).

Dado inválido vira recusa com a lista de erros (`{ ok: false, erros: [...] }`), nunca pânico. Os nomes dos campos são os dos arquivos salvos, por isso o `non_snake_case`.

Os motores não guardam texto de norma. A base normativa de cada módulo e as fórmulas da memória ficam em `fce-app/textos.json`.

## Programa (`fce-app`)

| Arquivo | Assunto |
| --- | --- |
| `modulos/` | Uma tela por arquivo: formulário, cálculo e o que mostrar. Ver [NOVO_MODULO.md](NOVO_MODULO.md) |
| `formulario.rs` | Tipos de campo, visibilidade e valores |
| `doc.rs`, `render.rs`, `fontes.rs` | O resultado (cartões, verificações, tabelas, figuras) composto em SVG e pintado na janela |
| `figuras.rs`, `icones.rs`, `icones/`, `logo/` | Desenhos de escolha, ícones e logotipo |
| `cena3d.rs` | Vista 3D, pintada por software, sem OpenGL |
| `dxf/` | Exportação DXF (R2000): em prancha, solto e o do conjunto |
| `impresso.rs`, `pdf.rs` | Relatório em PDF, em folhas A4, vetorial e pesquisável |
| `projeto.rs`, `betas.rs` | Arquivo de projeto, ligações, comparação com outro programa e leitura de arquivos de formatos antigos |
| `colar.rs`, `calculadora.rs` | Colar da planilha e a conta da calculadora |
| `bin/fce-cli.rs` | Linha de comando |
| `bin/fce.rs`, `bin/janela/` | A janela em FLTK: barra de cima (`topo.rs`), formulário (`form.rs`), botões de arquivo (`arquivos.rs`), projeto completo (`elementos.rs`), diálogos, aparência (`pele.rs`), autoteste (`conferir.rs`) |
| `tema.rs` | Cores, preferências e o que se pede ao Windows (tema, barra de título, Mica) |

A janela não conhece os módulos: monta os controles do formulário que cada um descreve, recalcula ao digitar e mostra os blocos do resultado. O caso salvo pela janela também abre na linha de comando.

Dados que vão dentro do executável: `textos.json` (base normativa e fórmulas), `dicionario.json` (verbetes e referências), `exemplos.json` (caso de exemplo de cada função) e `projeto.json` (projeto novo e projeto de exemplo).

O ícone dos executáveis é `icone.res`, ligado por `build.rs`. Depois de trocar os PNG de `logo/`, rode `cargo run -p ferramentas -- icone`.

## Linha de comando

```
fce-cli listar [--todas]                         lista as funções (--todas inclui as auxiliares)
fce-cli exemplo <funcao>                         mostra um caso de exemplo em JSON
fce-cli calcular <funcao> [caso.json] [--json]   calcula (sem arquivo, lê da entrada padrão)
fce-cli projeto <projeto.json> [--atualizar] [--gravar] [--memoria] [--kgf]
fce-cli desenhar <modulo> <saida.png|.svg|.pdf> [campo=valor ...] [--kgf] [--largura N] [--aba memoria|base]
fce-cli medir [arquivo.txt]                      abertura da janela, tempo de cada módulo e memória
```

`fce-cli desenhar` gera a imagem do resultado sem abrir a janela. Para ver acentos no console do Windows, rode `chcp 65001` antes.

## Como o resultado é garantido

- `fce-core/tests/golden.rs` repete os casos de `referencia/` e exige os mesmos campos, os mesmos textos e números iguais com tolerância relativa de 1e-9. Duas folgas estão documentadas no próprio arquivo: a posição da flecha máxima, que é mal condicionada, e o último algarismo da notação científica.
- `fce-core/tests/independente.rs` refaz a conta por outro caminho, em casos sorteados: equilíbrio e integração da seção, fibras, elementos e diferenças finitas, cunha de Coulomb, fórmula de Johansen, treliça espacial da torção, equilíbrio dos nós e dos banzos. As referências garantem que o programa não mudou; este arquivo, que a conta está certa.
- `fce-app/tests/` faz o mesmo com a vista 3D, o DXF, a conversão para kgf, o projeto e os arquivos de formatos antigos. Também refaz as contas escritas nas memórias (`memoria.rs`) e os exemplos do manual (`manual.rs`).
- O autoteste percorre a janela de verdade: calcula, confere o que foi pintado, troca kN e kgf, abre as abas e edita campos. A CI roda no Linux, com tela virtual, e no Windows, em 64 e 32 bits.

Quando a mudança do resultado é desejada, `FCE_REGRAVAR=1 cargo test` grava a resposta nova no lugar da antiga e mostra o que mudou. Confira por fora antes de aceitar e explique no CHANGELOG.

## Conferir a janela sem tela

`FCE_CAPTURA=saida.png fce` grava a imagem da janela depois de abrir. `FCE_PREPARO="modulo=est;campo=valor;tema=escuro"` deixa a janela num estado antes, e `FCE_CAPTURA=-` a mantém aberta. O workflow "Aparência da janela" fotografa a tela no Windows (`scripts/fotografar-janela.ps1`), porque a captura do próprio programa não mostra a barra de título nem o Mica.

## Desempenho

Num PC com Windows, 12 núcleos e 32 GB, com o executável de 32 bits: primeiro resultado na tela em 147 ms, pico de 54 MB de memória e 58 ms para desenhar Lajes, o módulo mais pesado. No pacote, `medir-desempenho.bat` faz a medição com dois cliques.
