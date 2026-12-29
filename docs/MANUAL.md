# Manual do FCE

Ferramenta de Conferência Estrutural, para concreto armado e fundações.

Versão {{VERSAO}}.

> **O FCE é uma ferramenta de conferência.** "Atende" quer dizer que as verificações feitas pelo programa passaram, não que o projeto está aprovado. O engenheiro responsável confere os dados, os resultados e o que o programa não calcula.

## 1. Começar

### 1.1 Abrir o programa

Extraia a pasta do pacote e abra `fce.exe`. Não há instalação e não é preciso internet. Use o pacote de 64 bits, ou o de 32 se o Windows for de 32 bits.

O `fce-cli.exe`, na mesma pasta, é a linha de comando, para conferência e automação.

### 1.2 Digitar

- Use vírgula para decimal: `12,5`. Ponto seguido de três algarismos é milhar: `1.500` é mil e quinhentos.
- O resultado muda enquanto você digita. Dado inválido limpa o resultado e a mensagem diz qual campo corrigir.
- **kN ou kgf** troca as unidades da tela inteira. O cálculo é o mesmo.
- As cargas são características, sem γ, salvo onde a tela pede valor de cálculo.
- "Exemplo" e "Restaurar" voltam aos dados iniciais.

### 1.3 Ler o resultado

| Situação | Quer dizer |
| --- | --- |
| Atende, Passa | Todas as verificações feitas passaram. |
| Passa com ajuste, Pendente, Revisar | Nada reprovou, mas há uma conferência a fazer. O motivo aparece na tela. |
| Não atende, Não passa | Alguma verificação reprovou. A linha diz qual e por quanto. |

Cada módulo mostra a memória de cálculo e o quadro "Base normativa", com a situação de cada critério: conferido no texto da norma, **a confirmar** ou escolha do programa. A lista inteira está em [CONFERENCIA.md](CONFERENCIA.md). Leia os itens "a confirmar" antes de usar o resultado.

### 1.4 Combinação das ações

O padrão é o da NBR 6118, com γ de 1,40 na permanente e na variável. As outras opções ficam no próprio módulo:

| Opção | Permanente | Variável |
| --- | ---: | ---: |
| NBR 6118, normal (padrão) | 1,40 | 1,40 |
| NBR 8681, ações agrupadas | 1,35 | 1,50 |
| Separada: peso próprio 1,35 | 1,50 | 1,50 |
| Especial ou de construção (NBR 8681) | 1,25 | 1,30 |
| Excepcional (NBR 8681) | 1,15 | 1,00 |

Os módulos também aceitam coeficientes próprios. Em Flexão, Flexão composta e Cisalhamento há um γf único, no campo da tela.

### 1.5 Vista 3D

Existe em Viga, Lajes, Pilares, Sapatas, Blocos, Estacas e Empuxo. Arraste para girar. Há vistas prontas (isométrica, planta, frente e lado), botões de aproximar e caixas para ligar e desligar concreto, barras, cargas e rótulos. Na viga, uma lista mostra a viga inteira ou um vão.

### 1.6 Guardar, exportar e imprimir

| O que | Onde |
| --- | --- |
| Salvar e abrir o módulo | Menu Arquivo |
| Projeto com vários elementos | Projeto |
| Relatório | Exportar › Relatório em PDF (Ctrl+P); para o texto puro, Salvar texto |
| Imagem | Exportar › Salvar imagem |
| DXF | Exportar › DXF em prancha ou DXF solto; na aba Projeto, o do conjunto |

O botão de colar em cima de cada tabela troca as linhas pelas que você copiou do Excel, na ordem das colunas e nas unidades da tela.

Para trazer vários pilares de uma vez, use a aba Projeto, seção "Pilares do Excel". Cada linha tem nome, b, h, ℓe e N e, se quiser, MA,x, MB,x, MA,y e MB,y. Cada uma vira um pilar de um lance, com toda a carga como permanente e sem somar o peso próprio.

**Calculadora.** Abre pelo ícone na barra de cima ou com F9 e fica na frente enquanto você trabalha. Aceita vírgula ou ponto decimal, parênteses, potência (`^`), `%`, `!`, funções e `Ans`, o último resultado. Clicar numa conta da lista traz o resultado dela.

O PDF sai em A4, com identificação, dados de entrada, resultado com os desenhos, memória e base normativa; dá para tirar o que não interessa. Para imprimir, deixe marcado "Abrir depois de salvar". Na aba Projeto entram o resumo e todos os elementos. Obra, responsável e escolhas ficam em `fce-relatorio.json`, ao lado do programa.

O DXF existe em Viga completa, Lajes, Pilares, Sapatas, Blocos, Estacas e Empuxo (com a verificação do muro ligada). Sai em prancha ou solto, em centímetros. O do conjunto junta os desenhos soltos de todos os elementos. Os arquivos passam sem erro no `ezdxf`, um leitor independente, e o de Lajes foi aberto no AutoCAD. Os outros usam a mesma estrutura, mas ainda não foram testados lá: confira escala e textos antes de emitir.

## 2. Vigas

### 2.1 Viga

Viga contínua de até 10 vãos, com balanços.

**Dados.** Para cada vão: comprimento, seção (retangular, T, L ou L invertida), cargas distribuídas, cargas concentradas, momentos, torção e força normal. Para cada apoio: simples, engaste, mola ou livre (só na ponta), e a largura. O peso próprio entra sozinho, se marcado.

**Topo em relação à laje.** 0 é no nível da laje, `−10` rebaixa 10 cm e `40` sobe 40 cm (semi-invertida). Uma viga 20×40, 20×80 e 20×40 com o vão do meio 40 cm acima da laje se faz com `40` nesse vão. Onde há degrau, cada vão tem as suas barras de cima, e o vão que sobe recebe estribos para suspender a carga.

**Barras.** Em branco, o programa escolhe. Para fixar, escreva `4ø16`; no estribo, `5c/15`.

**Furos na alma.** Circular ou retangular, com x a partir do começo do vão e y a partir da face de baixo, os dois até o centro do furo. O programa separa três casos:

- *Dispensa:* furo na zona tracionada, a pelo menos 2h da face do apoio, com até 12 cm (retangular) ou 12,5 cm (circular) e h/3, e a pelo menos 2h do furo vizinho. Não pede reforço.
- *Com reforço:* fora da dispensa, o trecho é calculado como quadro. A força nos banzos é M/z, o banzo comprimido leva pelo menos 80% do cortante e o tracionado pelo menos 20%. Saem as barras junto do furo, os estribos dos banzos e os estribos de suspensão dos dois lados, já no quadro de ferros. O resultado fica marcado com asterisco: confirme com bielas e tirantes.
- *Não passa:* furo com mais de h/3 de altura, a menos de 2h do apoio, a menos de h do vizinho, em vão com torção ou sem o concreto mínimo em cima e embaixo.

A flecha não leva os furos em conta. No furo retangular com reforço, acrescente barras inclinadas nos cantos: a norma as pede, mas não dá a quantidade. Furo vertical, de cima a baixo da viga, não é tratado.

**Viga alavanca.** No vão da ponta, use "+ viga alavanca". O botão cria um balanço ou aproveita o que já existe. A ponta livre é a divisa, com o pilar encostado nela, e o apoio do balanço é o centro da sapata: o comprimento do vão é a distância entre os dois, em geral metade da sapata. Informe as cargas características do pilar, as medidas dele e da sapata e a tensão admissível do solo. O programa confere:

- a tensão no solo, com 5% da carga permanente pelo peso da sapata;
- a tensão no encontro do pilar com a viga;
- a ancoragem das barras de cima dentro do pilar.

Quando o pilar fica a uma distância do eixo da sapata menor ou igual à altura útil, o balanço é um consolo, e o programa também:

- calcula o tirante;
- põe a costura no quadro de ferros: estribos horizontais com pelo menos 40% do tirante (50% abaixo de metade da altura útil);
- troca o gancho vertical das barras de cima por alça horizontal. A norma não permite gancho vertical na ponta do consolo. Se a alça não couber, solde uma barra transversal nas pontas.

A força horizontal no pilar da divisa não entra na conta.

O programa mostra quanto o pilar da divisa alivia o pilar interno. Na fundação do pilar interno, desconte só metade desse alívio (NBR 6122:2022, 5.7). Se a soma dos alívios puder dar tração, dimensione essa fundação para a tração total ou para pelo menos 50% da compressão do pilar sem o alívio. Essa conta fica com você: a viga não conhece a carga do pilar interno.

A base da sapata se calcula no módulo Sapatas, com as reações da viga.

**O que calcula**

- Esforços com a variável entrando e saindo vão a vão, na posição mais desfavorável.
- Flexão simples e dupla, com flexão composta quando há força normal; cortante pelos modelos I e II; torção somada aos estribos e às barras.
- Flecha com fissuração e fluência, limite de L/250 (o dobro do comprimento em balanço).
- Abertura de fissura, corte e ancoragem das barras, armadura de pele acima de 60 cm de altura.
- Quadro de ferros, consumo e reações, separadas em permanente e variável.

**Critérios que convém saber**

- Cortante e momento negativo são os do eixo do apoio, sem redução.
- No momento de fissuração de seção com mesa, o coeficiente é 1,2, também com a mesa tracionada. É mais conservador que o valor de norma para T invertida.
- A torção em T e L usa só a alma. Em viga estreita, a área resistente é medida pelos eixos das barras de canto: com 14 cm de largura sobra pouco para a torção. O vão com tração não conta com o concreto no cortante.

**Não calcula:** dente Gerber, viga-parede, transição com pilar nascido e baldrame.

**Exemplo de abertura.** Vãos de 4,50 e 5,50 m e balanço de 1,50 m, seção 20×50, C30, CA-50, g de 14 e q de 8 kN/m (10 e 6 no balanço). Momento de 82,0 kN·m no segundo vão e de −106,5 kN·m em P2; barras de baixo 4ø12,5 no segundo vão; em P2, 3ø16; flecha total de 0,4 cm para o limite de 2,2 cm.

### 2.2 Seção avulsa

| Conta | Para quê |
| --- | --- |
| Flexão | Dimensiona ou verifica uma seção retangular ou T com o momento dado. Tem redistribuição (δ) e incêndio pelo método tabular. |
| Flexão composta | Força normal com momento, como pilar ou como viga. |
| Cisalhamento e torção | Modelos I e II, estribo inclinado, torção, opções de estribo (com torção, cada ramo desconta a parte dela) e laje sem estribo. |
| Flecha | Viga com vão ou balanço, cargas e momentos nas pontas; flecha imediata, diferida e fissura. |
| Só esforços | Diagramas de viga contínua, com envoltória, e envio do momento, do cortante ou do vão para as outras contas. |

## 3. Lajes

Laje maciça retangular, isolada, com cada borda apoiada, engastada ou livre.

**Dados.** Vãos entre eixos dos apoios, espessura, cobrimento, largura dos apoios, bordas, g e q em kN/m², materiais e método.

| Método | Quando usar |
| --- | --- |
| Marcus | Rápido. Subestima o momento positivo em relação a Czerny: use para pré-dimensionar. |
| Czerny | Placa elástica com ν = 0,2. É o indicado para fechar o cálculo. Com engaste em uma só das bordas opostas, os positivos são os do meio do vão, até 10 % menores que os máximos: o MEF dá os máximos. |
| Ruptura | Charneiras plásticas, com x/d limitado e razão mínima de 1,5 entre borda e vão. |
| MEF | Placa elástica em elementos finitos. É o único que aceita borda livre e balanço. |

**O que calcula:** momentos, armadura de cada faixa com a bitola escolhida, cortante sem estribo, reações por borda, flecha, fissura, espessura mínima, cobrimento, incêndio e quantitativo.

- Barras de 5,0 mm são sempre CA-60.
- A largura dos apoios entra no comprimento das barras. As barras do vão menor ficam na camada externa, com d' = c + Ø/2; as do outro vão, por dentro.
- As contas de carga, coeficientes, armadura mínima, flecha e fissura estão na memória de cálculo.
- Com λ acima de 2, a direção do vão menor é a principal.
- Em lajes vizinhas, informe em "Negativos adotados" o maior dos dois momentos da borda comum.
- "Levar para a viga" soma a reação média da borda num vão da Viga.
- "Flecha avulsa" faz a flecha isolada de uma laje, por faixa.

**Aberturas.** Até 8, retangulares ou circulares, com o centro medido dos eixos dos apoios esquerdo e inferior.

- O programa diz se a abertura tem a dispensa do item 13.2.5.2: laje armada em duas direções, lados até 1/10 do vão menor, faces a pelo menos 1/4 do vão dos apoios e a mais da metade do vão menor da vizinha.
- Com ou sem dispensa, ele repõe a armadura cortada com barras dos dois lados e confere se o concreto ao lado aguenta (21.3.4). Perto do apoio, confere também o cortante.
- O reforço entra no quantitativo, na vista 3D e no DXF. As barras cortadas não são descontadas do peso.
- Sem dispensa, a laje fica Pendente: a flecha e a fissura são as da laje sem abertura. Avalie se dá para aceitar.
- O modelo vale até lados de 1/4 do vão menor. Acima disso, como num vão de escada, use grelha ou elementos finitos.
- As barras inclinadas dos cantos (21.3.1) ficam com o projetista.

**Paredes e cargas concentradas.** Até 6, no total. Na parede, informe a carga por metro (espessura × altura × peso específico); na carga concentrada, o valor em kN e os lados.

- A carga se espalha a 45° até o plano médio da laje. O programa resolve a placa elástica por elementos finitos e soma o resultado aos momentos, às reações, ao cortante, à flecha e à fissura da carga uniforme.
- A soma usa os máximos, mesmo que estejam em pontos diferentes. Fica a favor da segurança.
- Uma parede que já entrou em g não deve ser lançada de novo aqui.
- Com o método de ruptura, essa parcela continua elástica, e o programa avisa.
- Sob cada carga concentrada o programa verifica a punção (19.5), na face da carga e a 2d dela, sem armadura de punção. Se não passar, aumente a espessura ou a área da carga.

**Borda livre e balanço.** Marque a borda como "Livre". Escolha também o método MEF. A laje precisa de um engaste ou de duas bordas opostas apoiadas.

- O vão da direção com borda livre vai do eixo do apoio até a ponta da laje.
- Cada faixa usa o maior momento da laje somado ao de torção, por isso o MEF pede um pouco mais de aço que Czerny quando as bordas são apoiadas.
- No balanço, a espessura mínima é de 10 cm e, com menos de 19 cm, os esforços de cálculo são majorados por γn = 1,95 − 0,05h. A flecha é limitada a 1/250 do dobro do comprimento.
- O engaste é tratado como perfeito. Se a laje vizinha ou a viga girar, a ponta desce mais do que o programa mostra.
- Lance a mureta ou o guarda-corpo em "Paredes e cargas concentradas".
- Ficam com o projetista: a continuação das barras de cima na laje vizinha, as barras de distribuição e a armadura de contorno da borda livre.
- Aberturas não são calculadas em laje com borda livre.

**Não calcula:** laje nervurada nem os momentos da laje lisa. O quantitativo não inclui emendas nem armadura de canto.

**Exemplos**

| Laje (C25, c = 2,5 cm, combinação padrão) | Método | Momentos (kN·m/m) | Flecha total |
| --- | --- | --- | ---: |
| 4,00×5,00 m, h = 12, quatro apoios, g = 1,0, q = 1,5 | Marcus | 6,79 e 4,35 | 4,43 mm |
| A mesma | Czerny | 7,75 e 5,50 | 4,43 mm |
| 5,00×5,00 m, h = 12, quatro engastes, g = 1,0, q = 2,5 | Czerny | 4,81 e 4,81; bordas 11,73 | 2,41 mm |
| 4,00×4,00 m, h = 12, engaste à esquerda e embaixo, g = 1,2, q = 3,0 | Ruptura, r = 1,5 | 4,03 e 4,03; bordas 6,05 | 1,76 mm |

### Punção

Laje lisa maciça sobre pilar interno, de borda ou de canto (Lajes › Seção avulsa › Punção).

**Dados.** A reação do pilar **naquele piso** e os momentos que a laje passa a ele, característicos, vêm do seu modelo da estrutura. As barras de cima são as da faixa do pilar mais 3d de cada lado. Em pilar de borda ou de canto, C1 é o lado perpendicular à borda livre, e o momento é o usual, com a laje girando para baixo, para dentro do vão.

**O que o programa faz**

- Confere a compressão do concreto na face do pilar e a tensão a 2d dela, com o momento.
- Se falta resistência, dimensiona conectores ou estribos: bitola, quantidade por contorno, distâncias e até onde a armadura vai.
- Tira do contorno o trecho atrás de aberturas a menos de 8d da face.
- Calcula as barras de baixo contra colapso progressivo.
- Marque "A estabilidade do prédio depende da laje" quando for o caso: a armadura passa a ser obrigatória.

**Não calcula:** os momentos fletores da laje lisa, capitel, protensão, pilar em L e pilar afastado da borda. Conectores precisam de resistência e ancoragem comprovadas por ensaio.

**Exemplo** (C30, h = 20 cm, c = 2,5 cm, Ø12,5 a cada 12 cm nas duas direções): pilar interno de 40×40 cm com 400 kN e 20 kN·m. A 2d, τSd = 1,02 MPa contra 0,69 MPa sem armadura: 3 contornos de 12 conectores Ø10.

## 4. Pilares

Pilar de um ou mais lances, com seção retangular, circular, L ou T.

**Dados por lance.** Seção, altura, normal permanente e variável **acumulada** até o lance (o peso próprio dos lances de cima não desce sozinho), momentos no topo e na base e k de cada direção.

**Sinal dos momentos.** Topo e base com o mesmo sinal: curvatura simples. Sinais opostos: curvatura dupla. Isso muda αb e o efeito de segunda ordem; confira ao copiar valores de outro programa. Mx atua no plano de hy e My no plano de hx.

**O que calcula**

- Duas combinações por lance: normal máxima e normal mínima com a permanente favorável.
- Momento mínimo, esbeltez, segunda ordem local por curvatura aproximada ou rigidez κ.
- Flexão oblíqua com a linha neutra inclinada na seção real.
- Armadura, estribos, grampos, emenda do arranque, quantitativo e incêndio.
- Cortante e consolo só como triagem. O tirante do consolo se ancora com alça horizontal ou barra soldada, sem gancho vertical na ponta; esse detalhe fica com o projetista.

**Limites.** Lado mínimo de 14 cm, com esforços majorados abaixo de 19 cm. Armadura de até 4 % da seção fora da emenda. Com λ acima de 90 o resultado é uma estimativa e fica sempre em Revisar.

**Não calcula:** segunda ordem global, vento, torção e punção. Os esforços vêm do seu modelo da estrutura.

**Exemplo de abertura.** 20×40 cm, 300 cm de altura, C30, N de 420 + 180 kN, Mx de 12 e −6, My de 4 e −2 kN·m. Nd de 848,4 kN; λ de 26,0 e 52,0; Md de 22,9 e 36,9 kN·m; 6ø10, com 95 % da resistência; estribo ø5 c/10; emenda de 57,3 cm.

## 5. Fundações

Os três módulos trocam dados entre si e com Pilares: "Cargas do pilar", "Carga admissível da estaca" e "Maior reação do bloco". "Usar estes materiais nos três" mostra o que muda antes de aplicar.

### 5.1 Sapatas

Sapata rígida isolada com pilar retangular centrado.

**Dados.** Seção do pilar, cargas, momentos, força horizontal, σadm e materiais. Lados e alturas em branco são calculados. O momento A inclina a sapata na direção do lado A.

- **Fator do peso próprio:** 1,05 estima a sapata e o solo. Use 1,00 se Nk já os inclui.
- **σadm** vem do estudo geotécnico. A majoração de 15 % ou 30 % pede a confirmação do caso.
- **Força horizontal** só entra no deslizamento: some à mão o momento que ela causa na base.
- **Momento** aumenta a tração da armadura: ela sai do equilíbrio da metade mais carregada da base.

**O que calcula:** dimensões, tensões no solo com a base toda comprimida, rigidez, compressão junto ao pilar, armadura pelo método das bielas, ancoragem, arranque, deslizamento e quantitativo.

**Não calcula:** sapata flexível, associada, corrida, de divisa ou com pilar excêntrico, recalque e capacidade do solo.

**Exemplo.** Pilar de 30×30 cm, Nk de 600 kN (permanente), σadm de 250 kPa, C25: sapata de 160×160×45 cm, tensão de 246,1 kPa, 14ø10 c/11,5 nas duas direções. Sem a bitola do arranque, fica Pendente; com ø10, atende.

### 5.2 Blocos sobre estacas

Bloco rígido sobre 1 a 8 estacas em disposições prontas, inclusive 3 em linha e 6 em hexágono, ou com coordenadas livres.

**Dados.** Disposição, espaçamento, diâmetro, pilar, altura, cargas permanentes e variáveis, momentos, forças horizontais, excentricidade de execução e materiais.

**Sinal dos momentos.** Mx carrega as estacas de y positivo e My as de x positivo, como em Pilares.

- A excentricidade de execução é aplicada em todos os sentidos e vale o pior.
- A NBR 6122 não fixa o espaçamento mínimo entre estacas: ele depende do tipo de estaca e da execução.
- Preveja lastro de concreto magro de pelo menos 5 cm, com a cabeça da estaca 5 cm acima dele (8.5.5).
- Marque "travado por vigas" só se as vigas de travamento existem na obra.
- Informe a carga admissível para conferir a maior reação.

**O que calcula:** reações, bielas com tg θ entre 0,57 e 2, tensões nos nós, tirantes com ancoragem, malha, armaduras lateral e superior, suspensão, flexão na face do pilar e quantitativo.

**Fica Pendente:** uma estaca, cinco ou mais estacas, suspensão, forças horizontais e majoração dos tirantes acima de 1,00.

**Não calcula:** bloco flexível, estaca tracionada, efeito de grupo e armadura das estacas. A quantidade das armaduras lateral e superior é escolha do programa e pode dominar o consumo: confira.

**Exemplo.** Quatro estacas de 40 cm a cada 120 cm, pilar de 60×60 cm, h de 110 cm, C30, Ngk de 1.200 kN, Mx de 15 e My de 30 kN·m, sem excentricidade e com travamento: bloco de 190×190×110 cm, reações de 306,1 a 343,6 kN, tirantes de até 193,3 kN com 4ø12,5.

### 5.3 Estacas

Capacidade de carga por SPT, pelos métodos de Aoki-Velloso, Décourt-Quaresma e Teixeira.

**Sondagem.** Uma linha por metro: profundidade, N e solo. Dá para colar do Excel. N aceita a notação do boletim (`3/15 – 4/15 – 5/15`). Com várias sondagens da mesma região, a carga pode sair pela estatística da NBR 6122.

- **Cota e comprimento são diferentes:** a cota é medida do terreno; o comprimento desconta os metros desprezados.
- **Segurança:** FS de 2,0 no atrito e na ponta, ou os fatores ξ1 e ξ2 pelo número de furos. O programa avisa se o FS global ficar abaixo de 2,0.
- **Limitar a ponta ao atrito** (Rp ≤ Rl) vem ligado; é exigência da norma para hélice contínua e escavada com fluido. O projeto deve dizer que conta com a ponta.
- Com "Todos", vale o menor dos três métodos em cada cota.

**O que calcula:** carga admissível por cota, menor comprimento para a carga pedida, compressão da estaca pela Tabela 4 da NBR 6122 e número mínimo de furos.

**Não calcula:** efeito de grupo, atrito negativo, recalque, tração, forças horizontais e armadura da estaca. Compare pelo menos dois métodos e confirme com o estudo geotécnico.

**Exemplo de abertura.** Hélice contínua de 40 cm com a ponta em 12 m: 818,6 kN por Aoki-Velloso, 712,5 kN por Décourt-Quaresma e 962,6 kN por Teixeira, já sem o peso próprio. Vale 712,5 kN.

## 6. Empuxo e muro de arrimo

Empuxo ativo, em repouso ou passivo, por Rankine ou Coulomb, com sobrecarga, nível d'água, coesão e terrapleno inclinado. Marque "Verificar tombamento, deslizamento e base" para calcular um muro de gravidade ou em L.

- Critérios: tombamento 2,0, deslizamento 1,5 e resultante no terço central. São os da NBR 11682:2009.
- A sobrecarga sobre o talão não ajuda na estabilidade.
- Sem σadm informada, a tensão no solo fica pendente.
- O empuxo passivo é resistência: com ele, a estabilidade do muro não é concluída.
- No muro em L, "Calcular a armadura" dá fuste e sapata por metro. O melhor resultado possível é Pendente, porque fissura, juntas, retração e drenagem não são verificadas.

**Não calcula:** estabilidade global, capacidade de carga e recalque do solo, drenagem, sismo e ancoragens.

**Exemplo.** Muro em L de 3,50 m, base de 2,20 m, fuste de 0,30 m, sapata de 0,35 m, γ de 18 kN/m³, φ de 30°, sobrecarga de 10 kPa e δ de 20°:

| | Rankine | Coulomb |
| --- | ---: | ---: |
| Empuxo horizontal (kN/m) | 48,42 | 40,58 |
| FS ao tombamento | 2,52 | 3,62 |
| FS ao deslizamento | 1,13 | 1,48 |
| Tensão máxima (kPa) | 160,0 | 133,7 |

O deslizamento reprova nos dois casos. Aumentar a base é o primeiro caminho.

## 7. Projeto completo

Reúne elementos já calculados: calcule no módulo e use "Guardar no projeto". Clique na linha da tabela para escolher o elemento e duas vezes para abrir.

- **Ligações:** laje na viga, viga no pilar, pilar na sapata ou no bloco, bloco e estaca. Cada uma aparece como Em dia, Desatualizada, Não aplicada ou Com erro. Atualizar troca a parcela antiga pela nova, sem somar de novo.
- **Materiais comuns:** fck, aço, classe de agressividade e combinação para todos, com a lista do que muda antes de aplicar. O cobrimento não muda.
- **Comparação com outro programa:** digite o valor que ele deu; diferença acima da tolerância (5 % de início) pede uma explicação.

Os botões "Levar" das telas somam a carga a cada clique. No projeto isso não acontece.

## 8. Dicionário e referências

O Dicionário tem 291 verbetes de estruturas, fundações e concreto. Referências lista as normas e a bibliografia de cada módulo.

## 9. Lista de conferência

1. Unidade da tela, fck, aço, cobrimento e classe de agressividade.
2. Combinação escolhida e parcelas permanente e variável separadas.
3. Vãos, bordas, apoios e larguras iguais aos da planta.
4. Sinal dos momentos em pilares, sapatas e blocos.
5. σadm e carga admissível da estaca vindas do estudo geotécnico.
6. Situação do resultado e motivo de cada Pendente ou Revisar.
7. Itens "a confirmar" da base normativa que afetam o caso.
8. O que o módulo não calcula, resolvido por fora.
9. Quantitativo e detalhes compatíveis com a obra.
10. Arquivo do projeto, memória e versão do programa guardados juntos.

## 10. Licença e responsabilidade

Copyright (C) 2026 Yago Roberto Reis Costa. Licença MIT: você pode usar, copiar, adaptar e distribuir, desde que mantenha o aviso de direito autoral e o texto da licença. Sem garantia de qualquer tipo. O texto das normas da ABNT não faz parte do programa: consulte as edições vigentes.

A janela se baseia em parte no trabalho do projeto FLTK (https://www.fltk.org). Os textos de licença de terceiros estão em `THIRD_PARTY_NOTICES.md` e, no pacote do Windows, na pasta `licencas`.
