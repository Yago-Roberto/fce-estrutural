<img src="fce-app/logo/logo.png" alt="" width="72" align="left">

# FCE

**Ferramenta de Conferência Estrutural**

Confere vigas, lajes, pilares, fundações e muros de concreto armado pela NBR 6118:2026. Programa gratuito para Windows, sem instalação e sem internet.

**[Baixar](https://github.com/yago-roberto/fce-estrutural/releases)** · **[Manual](docs/MANUAL.md)**

![Viga de dois vãos com balanço no FCE: diagramas de momento, cortante e flecha, armadura e o quanto cada limite foi usado](docs/imagens/viga.png)

## Para que serve

Para conferir um elemento em poucos minutos: o resultado de outro programa, uma conta à mão, um pré-dimensionamento, um exercício de aula. A cada número digitado, o FCE refaz o cálculo e mostra o que passa, o que não passa e por quanto.

| Módulo | O que confere |
| --- | --- |
| **Vigas** | Viga contínua de até 10 vãos: barras, estribos, torção, flecha, fissura, furos na alma, viga alavanca e quadro de ferros. Também flexão, flexão composta, cisalhamento, flecha e esforços em separado. |
| **Lajes** | Laje maciça por Marcus, Czerny, ruptura ou elementos finitos, com aberturas, paredes, cargas concentradas e balanço. Punção em laje lisa. |
| **Pilares** | Até 20 lances, seção retangular, circular, L ou T, flexão oblíqua, estribos, emendas e incêndio. |
| **Fundações** | Sapata rígida, bloco de 1 a 8 estacas e capacidade de estaca por SPT (Aoki-Velloso, Décourt-Quaresma e Teixeira). |
| **Empuxo e muro** | Rankine ou Coulomb, nível d'água, tombamento, deslizamento, tensão no solo e armadura do muro em L. |
| **Projeto** | Junta os elementos e leva a carga de um para o outro. |

Cada módulo traz a memória de cálculo aberta, relatório em PDF e resultados em kN ou kgf. Os principais têm vista 3D e desenho em DXF.

![Vista 3D de um bloco sobre duas estacas, com bielas, tirantes e a reação de cada estaca](docs/imagens/bloco-3d.png)

## O que não faz

O FCE confere elementos isolados. Ele **não** faz a análise global da estrutura, vento, segunda ordem global, laje nervurada, viga-parede, dente Gerber, protensão, sapata flexível ou de divisa, nem recalque. Os esforços dos pilares e das lajes lisas vêm do seu modelo. A lista de cada módulo está no [manual](docs/MANUAL.md).

> [!IMPORTANT]
> O resultado não substitui o projeto nem a responsabilidade técnica do engenheiro. "Atende" quer dizer que as verificações feitas pelo programa passaram, não que o projeto está aprovado.

## Dá para confiar?

Confira você também. O programa foi feito para isso:

- **Cada critério tem fonte.** A aba "Base normativa" de cada módulo diz o item da norma e se ele foi conferido no texto, se ainda está "a confirmar" ou se é uma escolha do programa. A lista completa está em [CONFERENCIA.md](docs/CONFERENCIA.md).
- **Cada conta é refeita por outro caminho** nos testes automáticos, a cada mudança do programa.
- **Há comparação com exemplos publicados**, com as diferenças à vista, em [VALIDACAO.md](docs/VALIDACAO.md).

Normas: NBR 6118:2026, NBR 8681:2025, NBR 6122:2022, NBR 6484:2020, NBR 15200:2024, NBR 8036:1983 e NBR 11682:2009. O texto delas não faz parte do programa; consulte as edições vigentes. A bibliografia está em [REFERENCIAS.md](docs/REFERENCIAS.md).

## Baixar e abrir

1. Na [página de versões](https://github.com/yago-roberto/fce-estrutural/releases), baixe o `.zip` de 64 bits. Use o de 32 bits só se o seu Windows for de 32.
2. Extraia a pasta inteira.
3. Abra `fce.exe`. Para remover, apague a pasta.

Na primeira vez, o Windows pode avisar que protegeu o computador, porque o programa não tem assinatura digital. Se você baixou por esta página, clique em "Mais informações" e em "Executar assim mesmo". O arquivo `SHA256SUMS.txt` da versão permite conferir o download.

O que mudou em cada versão está no [histórico de mudanças](CHANGELOG.md).

## Uso em aula, em pesquisa e em outros programas

A [licença MIT](LICENSE) permite usar, copiar, adaptar e distribuir, inclusive em outros programas, desde que o aviso de direito autoral e o texto da licença sejam mantidos. O programa vem sem garantia. Para citar num trabalho, use "Cite this repository", nesta página.

Achou um resultado estranho, um critério que falta ou um exemplo para comparar? Abra uma [issue](https://github.com/yago-roberto/fce-estrutural/issues), com os dados de entrada e o valor que você esperava. Não envie dados de cliente nem o texto das normas da ABNT.

## Para quem programa

Feito em Rust. A janela usa o FLTK, que precisa de cmake e de um compilador de C++.

```
cargo build --release -p fce-app --features gui   # a janela (fce) e a linha de comando (fce-cli)
cargo test --release                              # núcleo, desenhos, DXF, projeto e documentos
```

Estrutura do código em [ARQUITETURA.md](docs/ARQUITETURA.md). Como criar um módulo em [NOVO_MODULO.md](docs/NOVO_MODULO.md).

## Autoria

Yago Roberto Reis Costa, com o Claude (Anthropic) como coautor principal do código, dos testes e da documentação. Detalhes em [AUTHORS.md](AUTHORS.md).

A janela se baseia em parte no trabalho do projeto FLTK (https://www.fltk.org). Licenças de terceiros em [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
