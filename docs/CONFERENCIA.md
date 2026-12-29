# Conferência da base normativa

> Arquivo gerado por `cargo run -p ferramentas -- docs` a partir de `fce-app/textos.json`, a mesma lista que a aba Norma mostra. Não edite à mão: mude a origem e gere de novo.

Situação de cada item: **conferido** (lido no texto da norma ou da fonte indicada), **a confirmar** (fonte ainda não conferida) e **outros** (escolha do programa: modelo, premissa, simplificação, escopo, opção do usuário).

## Resumo

| Módulo | Conferido | A confirmar | Outros | Total |
| --- | ---: | ---: | ---: | ---: |
| Núcleo comum | 18 | 0 | 1 | 19 |
| Vigas: viga completa | 25 | 1 | 9 | 35 |
| Vigas: flexão | 12 | 0 | 0 | 12 |
| Vigas: cisalhamento e torção | 14 | 3 | 0 | 17 |
| Pilares | 17 | 0 | 3 | 20 |
| Flexão composta | 6 | 0 | 4 | 10 |
| Lajes | 15 | 0 | 10 | 25 |
| Punção | 11 | 0 | 5 | 16 |
| Blocos sobre estacas | 15 | 0 | 5 | 20 |
| Estacas | 15 | 2 | 5 | 22 |
| Sapatas | 9 | 0 | 9 | 18 |
| Empuxo e muro de arrimo | 6 | 1 | 12 | 19 |
| Incêndio (NBR 15200) | 7 | 0 | 3 | 10 |
| **Total** | **170** | **7** | **66** | **243** |

Flechas e Viga contínua trazem as premissas no próprio módulo (`fce-app/src/modulos/flechas.rs` e `continua.rs`) e não entram na contagem acima.

## Pendências (itens "a confirmar")

### Vigas: viga completa

- Torção do vão: seção vazada equivalente, V_Sd/V_Rd2 + T_Sd/T_Rd2 ≤ 1, estribos do cortante e da torção somados ramo a ramo e barras longitudinais somadas às da flexão (17.5 e 17.7; a confirmar)

### Vigas: cisalhamento e torção

- Torção (seção vazada equivalente): he = A/u quando A/u ≥ 2c1, com c1 do eixo da barra de canto à face; senão he = A/u ≤ bw − 2c1, com Ae e ue medidos pelos eixos das barras de canto. TRd2 = 0,5·αv2·fcd·Ae·he·sen(2θ); A90/s = T_Sd/(2·Ae·fywd·cotθ); Asl = T_Sd·ue·cotθ/(2·Ae·fywd). As armaduras foram refeitas pela treliça espacial; falta ler o texto da edição de 2026 (17.5; a confirmar)
- Torção com cortante: V_Sd/V_Rd2 + T_Sd/T_Rd2 ≤ 1, estribos somados (17.7; a confirmar)
- Torção, armadura longitudinal mínima: 0,5·ρsw,mín·ue·he (17.5; a confirmar)

### Estacas

- Aoki-Velloso, opção Monteiro (1997): tabela alternativa de K e α (areia 730 kPa e 2,1 %, por exemplo). Não encontrei fonte pública que traga estes valores; vieram da planilha de origem (Monteiro (1997); a confirmar)
- Décourt-Quaresma em estaca escavada com lama: o programa usa o K da estaca cravada junto com os α e β de 1996; a fonte consultada traz K distinto para esse caso. Convenção a confirmar (Décourt (1996); a confirmar)

### Empuxo e muro de arrimo

- Atrito base-solo δb = 2φ/3 por padrão (editável, até φ), usado como tg δb no deslizamento (prática de projeto; a confirmar)

## Itens por módulo

### Núcleo comum

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Rótulo único da norma de concreto: ABNT NBR 6118:2026, 5ª edição, de 11/03/2026 | folha de rosto | conferido |
| fct,m = 0,3·fck^(2/3) (≤ C50); 2,12·ln[1 + 0,1(fck + 8)] (> C50); fctk,inf = 0,7·fct,m; fctk,sup = 1,3·fct,m; fctd = fctk,inf/γc | 8.2.5 | conferido |
| ηc = 1 (fck ≤ 40 MPa); (40/fck)^(1/3) (fck > 40 MPa); εc2, εcu e n do diagrama parábola-retângulo | 8.2.10.1 | conferido |
| λ = 0,8 e αc = 0,85 (≤ C50), reduzidos acima de C50; x/d ≤ 0,45 (≤ C50) e 0,35 (> C50) | 17.2.2 e) e 14.6.4.3 | conferido |
| Eci = αE·5600·√fck (≤ C50) ou 21500·αE·(fck/10 + 1,25)^(1/3) (> C50); Ecs = αi·Eci, αi = 0,8 + 0,2·fck/80 ≤ 1 | 8.2.8 | conferido |
| η1 = 2,25 (CA-50) e 1,00 (CA-25 e CA-60) na aderência; η3 = 1 (φ < 32 mm) ou (132 − φ)/100 | 9.3.2.1 e Tabela 8.2 | conferido |
| Boa aderência: barra com inclinação maior que 45°, ou, nas demais, no máximo 30 cm acima da face inferior ou da junta de concretagem (h < 60 cm) ou no mínimo 30 cm abaixo da face superior ou da junta (h ≥ 60 cm); fôrma deslizante: má aderência | 9.3.1 | conferido |
| η2 = 1,0 em boa aderência e 0,7 em má | 9.3.2.1 | conferido |
| lb = (φ/4)·(fyd/fbd); lb,nec = α·lb·As,calc/As,ef ≥ lb,mín = máx(0,3·lb; 10φ; 100 mm) | 9.4.2.4 e 9.4.2.5 | conferido |
| Taxa mínima ρmín da Tabela 17.3 (CA-50, d/h = 0,8, γc = 1,4, γs = 1,15) e piso absoluto de 0,15 % | 17.3.5.2.1 e Tabela 17.3 | conferido |
| Cortante sem armadura transversal: VRd1 = [τRd·k·(1,2 + 40ρ1) + 0,15·σcp]·bw·d, τRd = 0,25·fctd, k = \|1,6 − d\| ≥ 1, ρ1 ≤ 0,02 | 19.4.1 | conferido |
| Cobrimento nominal em contato com o solo: 30, 30, 40 e 50 mm (CAA I a IV) | 7.4.7 e Tabela 7.2 | conferido |
| Cobrimento nominal (Δc = 10 mm), concreto armado: laje 20, 25, 35 e 45 mm; viga e pilar 25, 30, 40 e 50 mm (CAA I a IV); protendido: laje 25, 30, 40 e 50; viga e pilar 30, 35, 45 e 55; pilar em contato com o solo junto à fundação ≥ 45 mm; dmáx ≤ 1,2·cnom | 7.4.7.6 e Tabela 7.2 | conferido |
| Abertura de fissura em concreto armado: wk ≤ 0,4 mm (CAA I), 0,3 mm (CAA II e III) e 0,2 mm (CAA IV), combinação frequente | 13.4.2 e Tabela 13.4 | conferido |
| γc e γs: normais 1,4 e 1,15; especiais ou de construção 1,2 e 1,15; excepcionais 1,2 e 1,0; γc × 1,1 em condições desfavoráveis de execução | 12.4.1 e Tabela 12.1 | conferido |
| Ações agrupadas pela NBR 8681: permanentes γg = 1,35 (normal), 1,25 (especial ou de construção), 1,15 (excepcional), 1,0 se favorável; variáveis em conjunto γq = 1,5, 1,3 e 1,0 | NBR 8681:2025, Tabelas 2 e 5 | conferido |
| Ações agrupadas pela NBR 6118: γg = γq = 1,4 (normal); 1,3 e 1,2 (especial ou de construção); 1,2 e 1,0 (excepcional) | Tabela 11.1 | conferido |
| Fatores ψ0, ψ1 e ψ2: edifícios residenciais 0,5, 0,4 e 0,3; comerciais e de acesso público 0,7, 0,6 e 0,4; bibliotecas, depósitos, garagens e coberturas 0,8, 0,7 e 0,6; vento 0,6, 0,3 e 0; temperatura 0,6, 0,5 e 0,3; silos e reservatórios 1,0 | NBR 8681:2025, Tabela 6 | conferido |
| Massa do aço 7.850 kg/m³; perdas de 10 % no quantitativo (valor editável) | premissa do programa | premissa do programa |

### Vigas: viga completa

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Esforços por análise linear (barras de Euler-Bernoulli, rigidez Ecs·Ic), com a variável em cada vão só quando agrava | 14.6.4.1 | conferido |
| Carga permanente de cada vão no γ mais desfavorável. A norma usa um só γ na viga inteira; o programa fica a favor da segurança | 11.7.1 | simplificação |
| M⁺ do vão não menor que o obtido com engaste perfeito nos apoios internos (opção ligada por padrão) | 14.6.6.1 a) | conferido |
| Largura colaborante da mesa: bw + b1 (um ou dois lados), b1 ≤ 0,10·a, a = L (biapoiado), 0,75L (uma ponta contínua), 0,60L (duas), 2L (balanço). O limite de metade da distância livre até a viga vizinha fica com quem informa bf | 14.6.2.2 | conferido |
| Em apoio extremo simples o momento que o pilar solidário transmite à viga não é calculado: use mola ou engaste na ponta | 14.6.6.1 c) | escopo (não verificado) |
| Flexão simples com retângulo de tensões: σcd = αc·ηc·fcd, y = λx, x/d ≤ 0,45 (≤ C50) ou 0,35; acima disso, armadura dupla | 17.2.2 e 14.6.4.3 | conferido |
| Armadura mínima: maior entre a do momento mínimo Md,mín = 0,8·W0·fctk,sup e 0,15 % da área da seção (em T e L, a área toda: interpretação do programa) | 17.3.5.2.1 | conferido |
| Cortante no eixo do apoio, sem redução: modelo I ou II, VRd2, Vc0 = 0,6·fctd·bw·d, ρsw,mín = 0,2·fctm/fywk; fywd ≤ 435 MPa | 17.4.1.1.1, 17.4.2.2 e 17.4.2.3 | conferido |
| Espaçamento máximo dos estribos: 0,6d ≤ 30 cm (VSd ≤ 0,67·VRd2) ou 0,3d ≤ 20 cm; transversal entre ramos: d ≤ 80 cm (VSd ≤ 0,20·VRd2) ou 0,6d ≤ 35 cm | 18.3.3.2 | conferido |
| Flecha imediata com a rigidez equivalente da norma, aplicada em 48 trechos por vão; Mr = α·fctm·Ic/yt (α = 1,2 em T, 1,5 retangular), carga quase permanente em todos os vãos | 17.3.2.1.1 e 17.3.1 | conferido |
| Flecha diferida: αf = Δξ/(1 + 50ρ′), ξ(t) = 0,68·0,996^t·t^0,32 (t < 70 meses), 2 depois | 17.3.2.1.2 | conferido |
| Limite de flecha de L/250 (2L/250 em balanço) e contraflecha de até L/350 | 13.3 e Tabela 13.3 | conferido |
| Abertura de fissura: o menor entre φ/(12,5η1)·σs/Es·3σs/fctm e φ/(12,5η1)·σs/Es·(4/ρr + 45), σs no estádio II com αe = 15, área de envolvimento até 7,5φ | 17.3.3.2 | conferido |
| Ancoragem no apoio extremo: força Rs = al/d·V, lb,nec com gancho ≥ máx(0,3lb; 10φ; 10 cm) e r + 5,5φ ≥ 6 cm; aço que chega ao apoio ≥ 1/3 do aço do vão (1/4 se o momento negativo passar da metade do positivo) | 18.3.2.4 e 18.3.2.4.1 | conferido |
| Decalagem do diagrama: al = 0,5d·cotθ·VSd/(VSd − Vc) ≥ 0,5d e ≤ d, com cotθ = 1 no modelo I; al = d se VSd ≤ Vc | 17.4.2.2 e 17.4.2.3 | conferido |
| Armadura de pele com h > 60 cm: 0,10 % de bw·h por face, até 5 cm²/m, espaçamento ≤ d/3 e ≤ 20 cm | 17.3.5.2.3 e 18.3.5 | conferido |
| Armadura máxima: As + A′s ≤ 4 % de Ac | 17.3.5.2.4 | conferido |
| Espaçamento livre entre barras: ah ≥ máx(2 cm; φ; 1,2·dmáx), av ≥ máx(2 cm; φ; 0,5·dmáx); até 3 camadas | 18.3.2.2 | conferido |
| L/h abaixo de 2 (biapoiada), 3 (contínua) ou 1 (balanço) é viga-parede: o cálculo é recusado como não aplicável | 18.3.1 e 22.4.1 | conferido |
| Peso próprio do concreto armado de 25 kN/m³ somado às cargas (pode ser desligado) | premissa do programa | opção do usuário |
| Torção do vão: seção vazada equivalente, V_Sd/V_Rd2 + T_Sd/T_Rd2 ≤ 1, estribos do cortante e da torção somados ramo a ramo e barras longitudinais somadas às da flexão | 17.5 e 17.7 | a confirmar |
| Barras longitudinais da torção espaçadas de até 35 cm no contorno do estribo | 18.3.4 | conferido |
| Força normal no vão: a seção com as barras adotadas é verificada como flexão normal composta, com o limite de x/d das vigas; na tração, cada face recebe a parcela que equilibra a força no centroide | 17.2.2 e 14.6.4.3 | conferido |
| Com tração no vão, V_c = 0 em toda a extensão; com compressão, o ganho em V_c não é usado | 17.4.2.2 | conferido |
| Vãos com topos em alturas diferentes: barras de cima próprias de cada vão, as do mais alto dobradas no apoio e as do mais baixo ancoradas retas no vizinho; detalhe do nó por conta do projetista | modelo do programa | modelo do programa |
| Vão com o topo acima da laje: toda a carga distribuída suspensa por estribos, As/s = carga de cálculo/fywd, somada à do cortante. A norma trata da carga que vem de outra viga; o programa estende a regra, a favor da segurança | 18.3.6 | modelo do programa |
| Armadura de suspensão para carga concentrada que vem de outra viga: não calculada, só avisada | 18.3.6 | escopo (não verificado) |
| Furo na alma sem verificação: na zona tracionada, a 2h ou mais da face do apoio, com até 12 cm (retangular) ou 12,5 cm (circular) e h/3, a 2h ou mais do furo vizinho, sem cortar barra. Em qualquer furo, 5 cm e 2 cobrimentos de concreto até cada face | 13.2.5.1 | conferido |
| Furo maior, com até h/3 de altura, a 2h do apoio e a h do vizinho: banzos calculados como quadro (Vierendeel), normal M/z, momento V·b/2 nas pontas, pelo menos 80 % do cortante no banzo comprimido e 20 % no tracionado, V/fywd de suspensão em cada lado. O resultado pede confirmação com bielas e tirantes | 21.3 (modelo do programa) | premissa do programa |
| Abertura fora da dispensa: armadura no contorno (barras dos banzos e estribos de suspensão, calculadas) e nos cantos (barras inclinadas, só em aviso). Furo vertical, na direção da altura, não é tratado | 21.3.1 e 21.3.3 | conferido |
| Viga alavanca: balanço com o pilar da divisa e apoio no centro da sapata; tensão no solo com a permanente majorada em 5 % pelo peso da sapata e do solo; desconto de só metade do alívio na fundação do pilar interno. A carga desse pilar não é dado da viga: se o alívio puder dar tração, o programa só avisa o que a norma pede | NBR 6122:2022, 5.6 e 5.7 | conferido |
| Viga alavanca com balanço a ≤ d é consolo (muito curto com a < 0,5d): costura mínima de 40 % do tirante em estribos horizontais em 2/3 de d, sem gancho vertical na divisa, armadura mínima do tirante igual à da viga e biela verificada pelo cortante equivalente no apoio | 22.5.1 | conferido |
| Consolo da viga alavanca: a medido até o eixo da sapata; tirante As = (0,1 + a/d)·Fd/fyd e, no muito curto, não menos que 0,8·Fd/(1,4·fyd), com 50 % de costura; estribos a cada 20 cm ou d/5 no máximo. Fórmulas da literatura: a norma pede o modelo e não dá a expressão. A força horizontal no pilar da divisa não entra | 22.5.1.3 (modelo do programa) | premissa do programa |
| Pilar da divisa na viga: tensão no nó ≤ 0,72·αv2·fcd; barras de cima com gancho (alça horizontal ou barra soldada no consolo), ancoradas dentro do pilar para a força al/d·V, ou a do tirante | 22.3.2 e 9.4.2.5 | conferido |
| Dente Gerber, viga-parede e suspensão de carga na aba não são calculados neste módulo | escopo (não verificado) | escopo (não verificado) |

### Vigas: flexão

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Tensão no concreto σcd = αc·ηc·fcd | 17.2.2 e) e 8.2.10.1 | conferido |
| ηc = 1 (fck ≤ 40 MPa); (40/fck)^(1/3) (fck > 40 MPa) | 8.2.10.1 | conferido |
| λ = 0,8 (≤ C50); 0,8 − (fck − 50)/400 (> C50) | 17.2.2 e) | conferido |
| αc = 0,85 (≤ C50); 0,85·[1 − (fck − 50)/200] (> C50) | 17.2.2 e) | conferido |
| fct,m = 0,3·fck^(2/3) (≤ C50); 2,12·ln[1 + 0,1(fck + 8)] (> C50); fctk,sup = 1,3·fct,m | 8.2.5 | conferido |
| Taxas mínimas ρmin (Tabela 17.3, C20 a C90, CA-50, d/h = 0,8, γc = 1,4, γs = 1,15); fora dessas condições o programa recalcula pelo momento mínimo | 17.3.5.2.1 e Tabela 17.3 | conferido |
| εcu = 3,5 ‰ (≤ C50); 2,6 + 35·[(90 − fck)/100]^4 ‰ (> C50) | 8.2.10.1 | conferido |
| Limite de ductilidade x/d ≤ 0,45 (≤ C50) e 0,35 (> C50) | 14.6.4.3 | conferido |
| Redistribuição de momentos: x/d ≤ (δ − 0,44)/1,25 (≤ C50) ou (δ − 0,56)/1,25 (> C50); δ ≥ 0,75 | 14.6.4.3 | conferido |
| Momento mínimo Md,min = 0,8·W0·fctk,sup e piso de 0,15 % da área da seção (na T, com a mesa: interpretação do programa, igual à da viga completa; a norma dispensa a mínima quando a armadura é calculada com momento igual ou maior que 2·Md, exceto em balanço, o que não é aplicado aqui) | 17.3.5.2.1 | conferido |
| Armadura máxima: As + A's ≤ 4 % de Ac | 17.3.5.2.4 | conferido |
| Es = 210 GPa; diagrama tensão-deformação bilinear do aço | 8.3.5 e 8.3.6 | conferido |

### Vigas: cisalhamento e torção

| Parâmetro | Item | Situação |
| --- | --- | --- |
| fct,m = 0,3·fck^(2/3) (≤ C50); 2,12·ln[1 + 0,1(fck + 8)] (> C50); fctk,inf = 0,7·fct,m | 8.2.5 | conferido |
| Armadura transversal mínima: ρsw = Asw/(bw·s·senα) ≥ 0,2·fct,m/fywk; exceção: bw > 5d (tratar como laje) | 17.4.1.1.1 e 17.4.1.1.2 | conferido |
| Cortante junto a apoio direto: constante entre o apoio e d/2 da face (carga distribuída); as reduções não valem para a biela nem em apoio indireto; usar o cortante nas faces dos apoios | 17.4.1.2.1 e 17.4.2.1 | conferido |
| Modelo I (θ = 45°): V_Rd2 = 0,27·αv2·fcd·bw·d, αv2 = 1 − fck/250 | 17.4.2.2-a | conferido |
| V_Rd3 = V_c + V_sw; V_c0 = 0,6·fctd·bw·d (flexão simples); V_sw = (Asw/s)·0,9·d·fywd·(senα + cosα) | 17.4.2.2-b | conferido |
| fywd = fyd para estribos, sem passar de 435 MPa | 17.4.2.2-b | conferido |
| Modelo II (30° ≤ θ ≤ 45°): V_Rd2 = 0,54·αv2·fcd·bw·d·sen²θ·(cotα + cotθ); V_sw = (Asw/s)·0,9·d·fywd·(cotα + cotθ)·senα | 17.4.2.3-a e b | conferido |
| Modelo II: V_c = V_c1 = V_c0 se V_Sd ≤ V_c0; V_c1 = 0 em V_Sd = V_Rd2, com interpolação linear | 17.4.2.3-b | conferido |
| Espaçamento s ≤ 0,6d e 300 mm (V_Sd ≤ 0,67·V_Rd2); s ≤ 0,3d e 200 mm (caso contrário) | 18.3.3.2 | conferido |
| Espaçamento transversal st ≤ d e 800 mm (V_Sd ≤ 0,20·V_Rd2); st ≤ 0,6d e 350 mm (caso contrário) | 18.3.3.2 | conferido |
| Diâmetro do estribo: 5 mm ≤ φt ≤ bw/10; barra lisa: φt ≤ 12 mm | 18.3.3.2 | conferido |
| Modelo II: a_ℓ = 0,5d·[V_Sd,max/(V_Sd,max − V_c)·(cotθ + cotα) − cotα] ≤ d; a_ℓ ≥ 0,5d (≥ 0,2d com estribos a 45°); a_ℓ = d se V_Sd,max ≤ V_c | 17.4.2.3-c | conferido |
| Força corrigida no banzo tracionado: F_Sd,cor = M_Sd/z + \|V_Sd\|·a_ℓ/d ≤ M_Sd,max/z_max | 17.4.2.2-c | conferido |
| Modelo I: a_ℓ = 0,5d·[V_Sd,max/(V_Sd,max − V_c)·(1 + cotα) − cotα] ≤ d; a_ℓ ≥ 0,5d (≥ 0,2d com estribos a 45°); a_ℓ = d se V_Sd,max ≤ V_c | 17.4.2.2-c | conferido |
| Torção (seção vazada equivalente): he = A/u quando A/u ≥ 2c1, com c1 do eixo da barra de canto à face; senão he = A/u ≤ bw − 2c1, com Ae e ue medidos pelos eixos das barras de canto. TRd2 = 0,5·αv2·fcd·Ae·he·sen(2θ); A90/s = T_Sd/(2·Ae·fywd·cotθ); Asl = T_Sd·ue·cotθ/(2·Ae·fywd). As armaduras foram refeitas pela treliça espacial; falta ler o texto da edição de 2026 | 17.5 | a confirmar |
| Torção com cortante: V_Sd/V_Rd2 + T_Sd/T_Rd2 ≤ 1, estribos somados | 17.7 | a confirmar |
| Torção, armadura longitudinal mínima: 0,5·ρsw,mín·ue·he | 17.5 | a confirmar |

### Pilares

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Dimensão mínima 19 cm; entre 14 e 19 cm, esforços majorados por γn = 1,95 − 0,05·b; área mínima 360 cm² | 13.2.3, Tabela 13.1 | conferido |
| Momento mínimo de 1ª ordem M1d,mín = Nd·(0,015 + 0,03·h), h em metros, em cada direção | 11.3.3.4.3 | conferido |
| Momento mínimo aplicado nas duas direções ao mesmo tempo, o que é mais exigente que a envoltória elíptica da Figura 11.3 | 11.3.3.4.3 | conferido |
| Esbeltez λ = ℓe/i, com i da seção real (h/√12 na retangular, D/4 na circular) e ℓe = k·L; λ ≤ 200 | 15.8.1 e 15.8.2 | conferido |
| Dispensa de efeitos locais de 2ª ordem se λ ≤ λ1 = (25 + 12,5·e1/h)/αb, com 35 ≤ λ1 ≤ 90. e1 vem do momento informado, sem o mínimo, o que dá λ1 menor ou igual | 15.8.2 | conferido |
| αb = 0,6 + 0,4·MB/MA ≥ 0,4 (biapoiado sem cargas transversais); 1,0 nos demais casos e quando os momentos são menores que o mínimo | 15.8.2 | conferido |
| Pilar-padrão com curvatura aproximada (λ ≤ 90): Md,tot = αb·M1d,A + Nd·ℓe²/10·(1/r) ≥ M1d,A, com αb·M1d,A ≥ M1d,mín; 1/r = 0,005/[h·(ν + 0,5)] ≤ 0,005/h | 11.3.3.4.3 e 15.8.3.3.2 | conferido |
| Pilar-padrão com rigidez κ aproximada (λ ≤ 90, retangular): Md,tot = αb·M1d,A/[1 − λ²/(120·κ/ν)], κ/ν = 32·(1 + 5·MRd,tot/(h·Nd)); com αb·M1d,A ≥ M1d,mín; forma direta pela equação do 2º grau com a = 5h, b = h²·Nd − Nd·ℓe²/320 − 5h·αb·M1d,A, c = −Nd·h²·αb·M1d,A | 15.8.3.3.3 | conferido |
| Pilares com λ > 90 (fluência obrigatória e diagramas M, N, 1/r) e λ > 140 (método geral): o programa só estima, com a fluência de 15.8.4, e reprova o lance | 15.8.3.3.4, 15.8.4 e 15.8.3.2 | fora do escopo |
| Flexão composta oblíqua pela integração das tensões na seção, com a linha neutra na inclinação que equilibra Nd e a direção de Md. A expressão simplificada com α = 1,2 não é usada | 17.2.2 | conferido |
| Concreto: diagrama parábola-retângulo, pico 0,85·ηc·fcd, εc2 e εcu de 8.2.10.1; domínios da Figura 17.1; aço elastoplástico com Es = 210 GPa e alongamento limite de 10 ‰ | 8.2.10.1, 17.2.2, 8.3.6 | conferido |
| Armadura longitudinal: As,mín = máx(0,15·Nd/fyd; 0,004·Ac); As,máx = 0,08·Ac, incluída a emenda. O programa limita a 0,04·Ac fora da emenda | 17.3.5.3 | conferido |
| Barras de 10 mm até 1/8 da menor dimensão; espaçamento livre ≥ máx(20 mm; φ; 1,2·dmáx do agregado); entre eixos ≤ 2× a menor dimensão e 400 mm; mínimo de 6 barras em seção circular e uma barra em cada vértice | 18.4.2 | conferido |
| Estribos: φt ≥ 5 mm e ≥ φ/4; espaçamento ≤ 200 mm, menor dimensão e 12φ (CA-50) ou 24φ (CA-25); o limite de 12φ foi estendido ao CA-60, que a norma não cita | 18.4.3 | conferido |
| Cada canto do estribo segura até duas barras por face, a no máximo 20φt dele; as outras recebem grampo suplementar | 18.2.4 | conferido |
| Emenda por traspasse: l0t = α0t·lb,nec, com α0t = 1,8 (metade das barras emendada na mesma seção) e lb ≥ 25φ | 9.4.2 e 9.5.2 | conferido |
| Seções L e T: resistência pela geometria real; 2ª ordem e momento mínimo nos eixos x e y, e λ também com o menor raio de giração na seção L. A norma só detalha a flexão oblíqua para seção retangular | 15.8 e 17.2.2 | modelo do programa |
| Cortante: modelo I com os momentos fora da conta, sem o ganho da compressão. Só triagem | 17.4.2.2 | conferido |
| Consolo: a ≤ d (muito curto com a < 0,5d), costura mínima de 40 % do tirante em estribos horizontais e armadura mínima do tirante igual à da viga b × h | 22.5.1 | conferido |
| Consolo, modelo: As,tirante = (Vd·(0,1 + a/d) + Hd)/fyd; no muito curto, não menos que (0,8·Vd/1,4 + Hd)/fyd, com 50 % de costura; cortante equivalente limitado a 0,27·αv2·fcd. Só triagem: a ancoragem do tirante (alça horizontal ou barra soldada, sem gancho vertical na ponta) fica com o projetista | 22.5.1.3 (modelo do programa) | premissa do programa |

### Flexão composta

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Hipóteses: seções planas, aço elastoplástico (Es = 210 GPa, εsu = 10 ‰), tração do concreto desprezada, domínios da Figura 17.1 (εcu e εc2 de 8.2.10.1) | 17.2.2 e 8.3.6 | conferido |
| Diagrama do concreto: retângulo de profundidade y = λx, com λ = 0,8 (fck ≤ 50 MPa) ou 0,8 − (fck − 50)/400, e tensão αc·ηc·fcd (αc = 0,85 ou 0,85·[1 − (fck − 50)/200]); 0,9 desse valor se a largura diminuir para a borda comprimida; ou parábola-retângulo com pico 0,85·ηc·fcd | 17.2.2 e) e 8.2.10.1 | conferido |
| Dutilidade (só vigas e lajes): x/d ≤ 0,45 (fck ≤ 50 MPa) ou 0,35 (50 < fck ≤ 90 MPa) | 14.6.4.3 e 17.2.3 | conferido |
| Pilares: As,mín = máx(0,15·Nd/fyd; 0,004·Ac) e As,máx = 0,08·Ac (inclusive nas emendas) | 17.3.5.3 | conferido |
| Vigas: As + A's ≤ 4 % de Ac fora da zona de emendas | 17.3.5.2.4 | conferido |
| Vigas: armadura mínima de tração obtida dimensionando a seção para Md,mín = 0,8·W0·fctk,sup, respeitada a taxa absoluta de 0,15 % | 17.3.5.2.1 | conferido |
| Extensão do critério de Md,mín à flexão composta de vigas (mesma força normal Nd atuando com Md,mín). O item 17.3.5.2.1 trata a armadura mínima de flexão simples; a extensão é escolha do programa | NBR 6118:2026, 17.3.5.2.1 (extensão) | premissa do programa |
| Força normal de tração em elemento tipo pilar: a norma não dá mínimo específico (conferido); adotada a taxa absoluta de 0,15 % de Ac por analogia | NBR 6118:2026, 17.3.5.2.1 (por analogia) | premissa do programa |
| Esforços de cálculo Nd = γf·Nk e Md = γf·Mk; efeitos de 2ª ordem e momento mínimo de 1ª ordem devem estar incluídos nos esforços informados | 15.8 e 11.3.3.4.3 | escopo |
| O concreto deslocado pelas barras comprimidas não é descontado (simplificação usual de projeto) | — | simplificação |

### Lajes

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Espessura mínima de lajes maciças: 7 cm (cobertura), 8 cm (piso), 10 cm (veículos ≤ 30 kN), 12 cm (veículos > 30 kN) | 13.2.4.1 | conferido |
| Teoria da elasticidade com ν = 0,2 para placas; Czerny (1976) e Marcus são soluções clássicas de placa elástica | 14.7.3 | conferido |
| Tabelas de Czerny refeitas por diferenças finitas, nos nove casos e em λ de 1 a 2. Com engaste em uma só das bordas opostas (casos 2, 3 e 5), os momentos positivos são os do meio do vão, até 10 % menores que os máximos da placa, que ficam fora do meio; o MEF do programa dá os máximos | conferência por outro método | recalculado |
| Marcus equivale, nos momentos positivos, a uma placa com ν = 0 (conferido por diferenças finitas); a norma pede ν = 0,2 na análise elástica. Com ν = 0,2 a placa dá de 5 a 22 % mais momento positivo no vão menor e muito mais no vão maior (Marcus fica em 34 a 88 % da placa); nos negativos de borda do vão menor Marcus fica entre −19 % e +7 % da placa. A diferença está quantificada; a escolha do método é do projetista | 14.7.3 | simplificação (diferença quantificada) |
| Análise plástica (charneiras): x/d ≤ 0,25 (fck ≤ 50 MPa) ou 0,15; razão mínima 1,5:1 entre momentos de borda e de vão | 14.7.4 | conferido |
| Reações: áreas das charneiras; 45° entre apoios iguais, 60° a partir do engaste se o outro é apoiado; consideradas uniformes no apoio | 14.7.6.1 | conferido |
| Alternância de sobrecargas dispensada se q ≤ 5 kN/m² e q ≤ 50 % da carga total | 14.7.1 | conferido |
| Armadura mínima: Tabela 19.1 (positiva em duas direções 0,67ρmín; negativa ρmín; negativa de borda 0,67ρmín; principal em uma direção ρmín; secundária ≥ 20 % da principal e ≥ 0,9 cm²/m). ρmín da Tabela 17.3 (a tabela é figura; valores recalculados pela regra de Md,mín) | 19.3.3.2 | conferido / recalculado |
| Ø ≤ h/8; espaçamento da armadura principal ≤ min(2h; 20 cm); secundária ≤ 33 cm e ≥ 20 % da principal; armadura positiva sem escalonamento | 20.1 | conferido |
| Cortante sem armadura transversal: VRd1 = [τRd·k·(1,2 + 40ρ1)]·bw·d, τRd = 0,25·fctd, k = \|1,6 − d\| ≥ 1, ρ1 ≤ 0,02 | 19.4.1 | conferido |
| Reação média de cada borda pela área da charneira (14.7.6.1), usada como carga na viga; cortante conferido com o pico da distribuição, com a armadura negativa na borda engastada e a positiva na apoiada | 14.7.6.1 / 19.4.1 | conferido |
| Flecha: placa elástica (Czerny) na combinação quase permanente, corrigida por Branson na faixa do vão menor e pela fluência (αf = Δξ, sem armadura de compressão); limite de vão menor/250. Não substitui um modelo de grelha ou de elementos finitos | 17.3.2 / 13.3 | simplificação |
| Abertura de fissura na combinação frequente, na faixa positiva do vão menor e na negativa de maior momento, com braço de alavanca de 0,87d; η1 = 2,25 (CA-50), 1,4 (CA-60) e 1,0 (CA-25); limites de 0,4 mm (CAA I), 0,3 mm (II e III) e 0,2 mm (IV) | 17.3.3 / Tabela 13.4 | simplificação |
| Comprimento das barras no quantitativo: positiva corrida de apoio a apoio, com gancho se faltar ancoragem (0,7·lb); negativa com 0,25 do vão e de borda com 0,20 do vão a partir da face, mais o trecho no apoio | premissa do programa | premissa do programa |
| Marcus nas 16 combinações de borda (nove pares de faixa) e compatibilização manual dos negativos entre lajes vizinhas, que o item 14.7.6.2 admite de forma simplificada | 14.7.6.2 | simplificação |
| Método dos elementos finitos: placa elástica delgada (ν = 0,2) com qualquer combinação de bordas apoiadas, engastadas e livres. Cada faixa usa o maior m + \|mxy\| da laje. O cortante na borda usa a reação média na largura de 1/4 do vão menor, até 1 m | 14.7.3 | modelo do programa |
| Laje em balanço: h mínimo de 10 cm e esforços de cálculo multiplicados por γn = 1,95 − 0,05h quando h < 19 cm | 13.2.4.1 e Tabela 13.2 | conferido |
| Flecha com borda livre: limite de 1/250 do vão equivalente, que é o dobro do comprimento no balanço | Tabela 13.3, notas 1 e 2 | conferido |
| Punção sob a carga concentrada: τSd ≤ τRd2 na face e ≤ τRd1 a 2d dela, sem armadura de punção. Perto de borda ou apoio, vale o menor perímetro, fechado em volta da carga ou aberto até a borda | 19.5.3.1 e 19.5.3.2 | conferido |
| A armadura de contorno da borda livre e a de canto, contra a torção, não são dimensionadas; ficam com o projetista | 20.1 e 20.2 | escopo (não verificado) |
| Parede e carga concentrada: placa elástica em elementos finitos (ν = 0,2), com a área carregada aberta a 45° até o plano médio. Os maiores momentos somam aos da carga uniforme mesmo quando ocorrem em pontos diferentes. O cortante na borda usa a reação média na largura de 1/4 do vão menor, até 1 m. O momento de torção não entra | modelo do programa | modelo do programa |
| Abertura que atravessa a laje: dispensa da verificação de resistência e deformação na laje armada em duas direções, com lados até 1/10 do vão menor, faces a pelo menos 1/4 do vão do eixo do apoio e a mais da metade do vão menor da abertura vizinha | 13.2.5.2 | conferido |
| Em qualquer abertura, a armadura interrompida é substituída por reforço equivalente e ancorado, e a seção de concreto que sobra equilibra os esforços da seção sem abertura | 21.3.4 | conferido |
| Seção ao lado da abertura: o momento e o cortante da largura interrompida passam para as faixas dos dois lados, cada uma com até 1/4 do vão menor, até a face do apoio ou o meio da distância à abertura vizinha. Usa o momento máximo da laje em qualquer posição. Vale para lados até 1/4 do vão menor. A flecha e a fissura não consideram a abertura | modelo do programa | modelo do programa |
| As barras complementares dos cantos da abertura não são dimensionadas; ficam com o projetista | 21.3.1 | escopo (não verificado) |

### Punção

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Contornos C (face), C′ (a 2d) e C″ (a 2d da última linha de armadura); τSd = FSd/(u·d), com d médio das duas direções; a carga da laje dentro do contorno pode ser descontada | NBR 6118:2026, 19.5.1 e 19.5.2.1 | conferido |
| Pilar interno com momento: τSd = FSd/(u·d) + K·MSd/(Wp·d), com K da Tabela 19.2 (interpolado) e 0,6 no circular; Wp é a integral de \|e\| ao longo do contorno | NBR 6118:2026, 19.5.2.2 | conferido |
| Pilar de borda: perímetro reduzido u*, com pontas de até 1,5d e 0,5·C1, e MSd1 descontado da excentricidade de u*; no plano paralelo à borda, K2 com C2/(2·C1) | NBR 6118:2026, 19.5.2.3 | conferido |
| Pilar de canto: uma verificação para cada borda livre, com o momento perpendicular a ela | NBR 6118:2026, 19.5.2.4 | conferido |
| Abertura a menos de 8d da face: sai do contorno o trecho entre as duas tangentes traçadas do centro do pilar | NBR 6118:2026, 19.5.2.6 | conferido |
| τRd2 = 0,27·αv·fcd no contorno C, com 20 % a mais em pilar interno de vãos parecidos e sem abertura junto dele | NBR 6118:2026, 19.5.3.1 | conferido |
| τRd1 = 0,13·ke·(100·ρ·fck)^(1/3), com ke = 1 + √(20/d) até 2 e ρ até 2 %, na faixa do pilar mais 3d de cada lado | NBR 6118:2026, 19.5.3.2 | conferido |
| τRd3 = 0,10·ke·(100·ρ·fck)^(1/3) + 1,5·(d/sr)·Asw·fywd/(u·d); fywd de 300 MPa (conector) ou 250 MPa (estribo) até h = 15 cm, chegando a 435 MPa com h = 35 cm | NBR 6118:2026, 19.5.3.3 e 19.4.2 | conferido |
| Armadura: três contornos ou mais, primeiro a até 0,5d da face, os outros a até 0,75d entre si, e até 2d entre barras no último; estribo com Ø até h/20 | NBR 6118:2026, 19.5.3.4 e 20.4 | conferido |
| Estabilidade global dependente da laje: a armadura equilibra pelo menos metade de FSd. O programa conta nessa parcela 1,5·(d/sr)·Asw·fywd | NBR 6118:2026, 19.5.3.5 | simplificação |
| Colapso progressivo: fyd·As,ccp ≥ 1,5·FSd, com γf = 1,2, em barras de baixo ancoradas além do último contorno; pelo menos duas por face | NBR 6118:2026, 19.5.4 e 20.3.1 | conferido |
| Espessura mínima de 16 cm para laje lisa | NBR 6118:2026, 13.2.4.1 | conferido |
| Pilar interno com momento nas duas direções: as duas parcelas somam. A norma só trata de uma direção por vez | NBR 6118:2026, 19.5.2.2 | modelo do programa |
| No contorno C do pilar de borda ou de canto, o perímetro também é o reduzido | NBR 6118:2026, 19.5.3.1 | modelo do programa |
| Pelo menos 5 cm entre barras no primeiro contorno | limite prático do programa | premissa do programa |
| Não calcula capitel, protensão, pilar em L, pilar afastado da borda livre nem os momentos fletores da laje lisa | NBR 6118:2026, 19.5.2.5, 19.5.5 e 14.7.8 | escopo (não verificado) |

### Blocos sobre estacas

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Bloco rígido ou flexível por critério análogo ao das sapatas: h ≥ (a − ap)/3 nas duas direções | 22.7.1 e 22.6.1 | conferido |
| Modelo 3D de bielas e tirantes; tração concentrada nas linhas sobre as estacas (faixas de 1,2Ø); inclinação das bielas 0,57 ≤ tg θ ≤ 2 | 22.7.2.1, 22.7.3 e 22.3.1 | conferido |
| Resistência das bielas e nós: fcd1 = 0,85·αv2·fcd (nó CCC, no pilar); fcd3 = 0,72·αv2·fcd (nó CCT, 1 tirante na estaca); fcd2 = 0,60·αv2·fcd (nó CTT, 2+ tirantes na estaca); αv2 = 1 − fck/250 | 22.3.2 / Emenda 1 (22.1) | conferido |
| Armadura de flexão: mais de 85 % nas faixas sobre as estacas, de face a face com gancho, ancoragem a partir da face interna das estacas; malha de distribuição com 20 % das trações em cada direção | 22.7.4.1.1 e 22.7.4.1.2 | conferido |
| Suspensão pedida quando o espaçamento entre estacas passa de 3h; a armadura de distribuição fica em 20 % das trações, abaixo dos 25 % que também a pediriam. Quantidade por critério do programa (20 % da carga vertical de cálculo), com o status em Pendente | 22.7.4.1.3 | conferido |
| Armaduras lateral e superior obrigatórias com duas ou mais estacas em linha | 22.7.4.1.5 | conferido |
| Quantidade adotada das armaduras lateral e superior: As/5 e 0,10 % de B·h por face. A norma não dá valor | 22.7.4.1.5 (quantidade é prática) | premissa do programa |
| Aderência fbd = η1·η2·η3·fctd, η1 = 2,25 (CA-50) e 1,00 (CA-25 e CA-60, Tabela 8.2 de 2026); lb = (Ø/4)(fyd/fbd); lb,nec = α·lb·As,calc/As,ef ≥ lb,mín = máx(0,3lb; 10Ø; 100 mm); α = 0,7 com gancho e cobrimento ≥ 3Ø | 9.3.2.1 e 9.4.2.4-5 | conferido |
| Pressão de contato do pilar: Nd ≤ Ac0·fcd·√(Ac1/Ac0) ≤ 3,3·fcd·Ac0 | 21.2.1 | conferido |
| Bloco de uma estaca: a norma pede considerar o fendilhamento (efeito de tração transversal) | 21.2 / 22.7.3 | conferido |
| Bloco de uma estaca: tração transversal 0,25·(1 − a/b)·Nd por direção. A norma não traz a fórmula; é a expressão usual da literatura | 21.2 / 22.7.3 (fórmula é da literatura) | premissa do programa |
| Pontos das bielas no pilar: o pilar é repartido em células (Voronoi com pesos) cuja resultante de tensões é igual à reação de cada estaca, com tensão linear equivalente a N e aos momentos; o ponto é o centro de gravidade da célula (dá a/4 em duas e quatro estacas e ≈ 0,3a em três, como em Blévot). Cada tirante adota a maior das forças das duas pontas | 22.7.3 | modelo do programa (com 5 ou mais estacas, Pendente) |
| Fator de majoração dos tirantes acima de 1,00 não consta na norma; fica como opção do usuário e deixa o status em Pendente | — | opção do usuário (fora da norma) |
| Fator de 1,15 sobre a tração (planilha de 2 estacas) não consta na norma; fica como opção do usuário | — | opção do usuário (fora da norma) |
| Espaçamento mínimo entre estacas: a NBR 6122:2022 não fixa valor (manda considerar a forma de transferência de carga e o processo executivo); só limita a sequência de execução (estacas a menos de 3Ø ou 5Ø em menos de 12 h). O aviso abaixo de 2,5Ø é prática, não norma | NBR 6122:2022, 8.3 e Anexos | conferido (não há valor na norma; o limite de 2,5Ø é prática) |
| Peso próprio do bloco deve ser considerado nas cargas das estacas, ou no mínimo 5 % da carga vertical permanente | NBR 6122:2022, 5.6 | conferido |
| Lastro de concreto magro obrigatório, com no mínimo 5 cm; a cabeça da estaca fica pelo menos 5 cm acima do lastro (embutida no bloco) | NBR 6122:2022, 8.5.5-e | conferido |
| Estacas isoladas ou em um único alinhamento: considerar os momentos das excentricidades executivas ou travar com vigas (o programa aplica a excentricidade informada na linha das estacas; a transversal fica Pendente sem o travamento). Blocos de estacas não alinhadas: aceita-se, sem correção ou reforço, até 10 % de acréscimo na carga axial de cálculo da estaca por excentricidade executiva observada em obra | NBR 6122:2022, 8.5.6.1 e 8.5.6.2 | conferido |
| Segurança da estaca (carga admissível): método semiempírico com fator de segurança global 2,0, ou Rk = mín(Rméd/ξ1; Rmín/ξ2) com fator de segurança = 1,4 (módulo Estacas); a carga admissível informada aqui é a do projeto de fundações | NBR 6122:2022, 6.2.1.2.1 | conferido |
| Cobrimento nominal em contato com o solo (Tabela 7.2): 30 mm (CAA I e II), 40 mm (CAA III), 50 mm (CAA IV); pilares em contato com o solo junto à fundação ≥ 45 mm (Nota d); dmáx ≤ 1,2·cnom | 7.4.7 / Tabela 7.2 | conferido |

### Estacas

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Método semiempírico: fator de segurança global 2,0 para a carga admissível (ou ponderador 1,4 na força resistente de cálculo) | NBR 6122:2022, 6.2.1.2.1 | conferido |
| Com n perfis de ensaio por região representativa: Rk = mín(Rméd/ξ1; Rmín/ξ2); Padm = Rk/1,4. ξ da Tabela 2 (n = 1 a 6 e ≥ 10), vezes 0,9 se houver ensaios complementares à sondagem a percussão | NBR 6122:2022, 6.2.1.2.1 e Tabela 2 | conferido |
| n de 7 a 9 perfis: a Tabela 2 passa de 6 para 10 ou mais; o programa usa os ξ de n = 6, sem interpolar, a favor da segurança | NBR 6122:2022, Tabela 2 | premissa do programa |
| Rméd e Rmín são a média e o menor valor da capacidade de cada furo (Ql + Qp) na mesma profundidade de ponta. A norma parte da média e dos mínimos dos resultados dos ensaios: calcular com um perfil só, com o menor N de cada cota, pode dar um Rmín menor | NBR 6122:2022, 6.2.1.2.1 | premissa do programa |
| Escavada com fluido e hélice contínua: se contar com a ponta, Rp ≤ Rl e Padm = (Rp + Rl)/2; sem contato efetivo, Rp = 0 e Padm = Rl/2; o projeto deve mencionar o critério (Anexos J e N) | NBR 6122:2022, 8.2.1.2 | conferido |
| Efeito de grupo: verificar o recalque da sapata fictícia a 1/3 do embutimento das estacas (não calculado aqui) | NBR 6122:2022, 8.3 | conferido |
| Índice N: golpes da 2ª e 3ª etapas de 15 cm; PH/PM = penetração sem golpes; ensaio interrompido (mais de 30 golpes em 15 cm ou 5 golpes sem avanço) não tem N definido | NBR 6484:2020, 5.2.3 | conferido |
| Número mínimo de furos SPT pela área em planta: 2 até 200 m², 3 até 400 m², 1 a cada 200 m² até 1.200 m², depois 1 a cada 400 m²; acima de 2.400 m² exige plano específico (o programa só avisa). | NBR 8036:1983, 4.1.1.2 | conferido |
| Aoki-Velloso: rl = α·K·N/F2 e rp = K·N/F1; tabela clássica de K e α (1975) e fatores F1 e F2 de pré-moldada, hélice contínua, Strauss, lama bentonítica, raiz e escavada (valores conferidos em artigo publicado: Albuquerque et al., Geotecnia n.º 108, 2006) | Aoki e Velloso (1975); Monteiro (2000, apud Albuquerque et al., 2006) | conferido (fonte pública) |
| Aoki-Velloso, opção Monteiro (1997): tabela alternativa de K e α (areia 730 kPa e 2,1 %, por exemplo). Não encontrei fonte pública que traga estes valores; vieram da planilha de origem | Monteiro (1997) | a confirmar |
| Escavada com diâmetro ≥ 70 cm: F1 = 3,5 e F2 = 7,0; escavada com lama bentonítica F1 = 3,5 e F2 = 4,5; raiz F1 = 2,2 e F2 = 2,4; hélice contínua F1 = 3,0 e F2 = 3,8; Strauss F1 = 4,2 e F2 = 3,9 (conferidos em fonte pública) | Monteiro (1997/2000), apud Albuquerque et al. (2006) | conferido (fonte pública) |
| Aoki-Velloso: Np é o N na cota da ponta, sem média com os metros vizinhos; N da ponta e do fuste limitado a 50 quando o limite está ligado | Aoki e Velloso (1975); Cintra e Aoki (2010) | conferido (fonte pública secundária) |
| Décourt-Quaresma: atrito calculado camada a camada com β da classe de cada camada e N limitado a 3 a 50 por camada, incluindo o metro da ponta no atrito. A formulação original usa N médio do fuste sem os metros da ponta, com teto menor para alguns tipos. A convenção camada a camada veio da planilha de origem e fica declarada | Décourt e Quaresma (1978/1982); Décourt (1996) | premissa do programa |
| Teixeira: Np é a média ponderada por comprimento no intervalo de 4 diâmetros acima a 1 diâmetro abaixo da ponta; atrito β·N camada a camada, N limitado a 4 a 40 | Teixeira (1996) | conferido (fonte pública secundária) |
| Não calculados: efeito de grupo e sapata fictícia, atrito negativo, recalque, tração, esforços horizontais, flambagem do fuste, nega e repique de cravação | NBR 6122:2022, 8.3 e anexos de execução | fora do escopo |
| Teixeira: Ql = β·N·U·L e Qp = α·Np·Ap (4 ≤ N ≤ 40); α por classe de solo (as oito classes originais) e tipo de estaca (cravada, escavada a céu aberto, raiz) e β = 4, 4 e 6 kPa para esses tipos, conferidos em material público secundário (notas de aula de universidades), não no artigo original | Teixeira (1996) | conferido (fonte pública secundária) |
| Teixeira, adaptações do programa: classes mistas de solo (areia silto-argilosa, silte areno-argiloso etc.) por interpolação, e uso da coluna "escavada" para hélice, Strauss e lama bentonítica | Teixeira (1996), adaptação | premissa do programa |
| Décourt-Quaresma: Ql = β·10·(N/3 + 1)·U·L; Qp = α·K·Np·Ap, Np média do N da ponta, do de cima e do de baixo; N limitado a 3–50; α e β de Décourt (1996) por solo e tipo de estaca; K = 120 (argila), 200 (silte argiloso), 250 (silte arenoso) e 400 kPa (areia), conferidos em artigo publicado (Albuquerque et al., 2006) | Décourt e Quaresma (1978); Décourt (1996) | conferido (fonte pública) |
| Décourt-Quaresma em estaca escavada com lama: o programa usa o K da estaca cravada junto com os α e β de 1996; a fonte consultada traz K distinto para esse caso. Convenção a confirmar | Décourt (1996) | a confirmar |
| Estacas moldadas in loco: γf = 1,4 nas ações; γc e fck mínimo da Tabela 4 (γc de 1,6 a 5,0); γs = 1,15; armadura mínima 0,4 % em comprimento mínimo conforme o tipo | NBR 6122:2022, 8.6.3 e Tabela 4 | conferido |
| Tensão de compressão simples atuante abaixo da qual não é necessário armar (exceto ligação com o bloco): 5,0 MPa (escavada sem fluido / Strauss / tubulão) ou 6,0 MPa (hélice contínua / escavada com fluido), comparada com Nk/Ac | NBR 6122:2022, Tabela 4 | conferido |
| Peso próprio da estaca (25 kN/m³) descontado opcionalmente da carga admissível líquida (consideração de peso próprio de elementos de fundação) | NBR 6122:2022, 5.6 | conferido |

### Sapatas

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Sapata rígida: h de pelo menos (a menos ap)/3 nas duas direções. O programa só dimensiona sapata rígida. Sapata flexível pede outro modelo e reprova aqui | NBR 6118:2026, 22.6.1 | conferido |
| Sapata rígida: tração na armadura distribuída de forma uniforme na largura da sapata, em cada direção | NBR 6118:2026, 22.6.2.2 a) | conferido |
| Sapata rígida: sem verificação de punção. Verifica-se a compressão diagonal no contorno do pilar, τSd até τRd2 igual a 0,27 vezes αv vezes fcd, com αv igual a 1 menos fck/250. O programa usa a menor altura útil das duas camadas | NBR 6118:2026, 22.6.2.2 b) e 19.5.3.1 | conferido |
| Tração pelo método das bielas, T igual a Nd vezes (L menos ap) dividido por (8 vezes d), com d de cada camada. A norma admite modelos de bielas e tirantes, sem trazer esta expressão, que é a clássica do método | NBR 6118:2026, 22.6.3 | modelo do programa |
| Com momento, a tração vem do equilíbrio da metade mais carregada da base, com reação do solo linear e sem tração: com a base toda comprimida, T cresce por 1 mais (e/L) vezes (4L menos 3ap)/(L menos ap), com e igual a Md/Nd. A carga do pilar fica a ap/4 do eixo, como na carga centrada, a favor da segurança. Conferido por integração da reação e contra a flexão na face do pilar | equilíbrio, no método das bielas (22.6.3) | modelo do programa |
| Barras de face a face, com gancho nas duas extremidades. Para Ø de 25 mm ou mais, verificar também o fendilhamento no plano horizontal, que fica pendente aqui | NBR 6118:2026, 22.6.4.1.1 | conferido, fendilhamento pendente |
| Ancoragem reta sem aproveitar o gancho: fbd igual a η1 vezes η2 vezes η3 vezes fctd, com η1 da Tabela 8.2 (2,25 para CA-50 e 1,00 para CA-25 e CA-60), η2 igual a 1,0 em boa aderência e η3 igual a 1,0 para Ø menor que 32 mm. lb igual a (Ø/4) vezes (fyd/fbd). lb,nec igual a lb vezes As,calc/As,ef, no mínimo o maior entre 0,3 lb, 10Ø e 100 mm, contra o trecho entre a extremidade da barra e a face do pilar | NBR 6118:2026, 8.3.2, 9.3.2.1, 9.4.2.4 e 9.4.2.5 | conferido |
| Espaçamento entre barras entre 7 e 20 cm e altura de borda h0 de pelo menos o maior entre 15 cm e h/3. São critérios declarados do programa, sem item próprio citado | critério do programa | premissa do programa |
| Armadura mínima: ρmín da Tabela 17.3 aplicada a B vezes h e A vezes h, por analogia. O item 22.6 não fixa taxa mínima para sapatas. Armadura máxima de 4% da seção, também por analogia declarada | NBR 6118:2026, 17.3.5.2.1, por analogia | premissa do programa |
| Arranque do pilar: triagem conservadora com lb integral de tração, sem gancho e sem redução pela tensão real, contra h menos d'. Sem a bitola informada, ou com lb maior que o disponível, o status fica no máximo Pendente | NBR 6118:2026, 22.6.4.1.2 | premissa do programa (triagem) |
| Peso próprio e do solo sobre a sapata: considerar, ou no mínimo 5% da carga vertical permanente. O programa multiplica Nk inteiro pelo fator editável, com padrão declarado de 1,05, o que cobre os 5% da parcela permanente. Fator igual a 1,00 exige o peso já incluído em Nk | NBR 6122:2022, 5.6 | conferido |
| Majoração da σadm: nenhuma por padrão. Até 15% com vento como ação variável principal e fator de segurança global de pelo menos 1,6. Até 30% só em galpões, torres, reservatórios elevados, silos, torres eólicas e de telecomunicações e tanques. Sem a confirmação do usuário, status no máximo Pendente | NBR 6122:2022, 6.3.2 | conferido |
| Dimensão mínima em planta de 60 cm, com reprovação no status | NBR 6122:2022, 7.7.1 | conferido |
| Carga excêntrica: o solo não resiste à tração e a área comprimida deve ser de no mínimo 2/3 da total em valores característicos, ou 50% em valores de cálculo. O programa é mais restritivo e exige a base toda comprimida, com a resultante dentro do núcleo central | NBR 6122:2022, 7.6.2 | premissa do programa |
| Deslizamento: triagem por atrito na base, fator de segurança igual a μ vezes a carga permanente (com o peso próprio) dividido por Hk, com critério declarado de pelo menos 1,5 em valores característicos e sem empuxo passivo. Tombamento fica coberto pela exigência de base toda comprimida | triagem do programa | premissa do programa (triagem) |
| Combinações: γg na parcela permanente e γq na variável, a mesma regra de Pilares e Blocos. Padrão 1,40 e 1,40; a NBR 8681 agrupada (1,35 e 1,50) é opção. γc e γs da Tabela 12.1 conforme o tipo de combinação | NBR 6118:2026, Tabela 11.1; NBR 8681:2025, Tabelas 2 e 5 | conferido |
| Quantitativo: barra de face a face com gancho reto de 8Ø em cada ponta, sem desconto das dobras, aço com 7.850 kg/m³ e perdas de 10% declaradas à parte. Volume de concreto pelo prisma de base com tronco acima de h0. Lastro de 5 cm com folga declarada de 5 cm por lado | critério do programa | premissa do programa |
| Fora do escopo: capacidade de suporte do solo (σadm é dado de entrada), recalques, profundidade mínima e lastro executado, armadura de arranque detalhada do pilar, sapata flexível, sapata associada e bloco sobre estacas | NBR 6122:2022, seção 6 e 7.7 | escopo, não verificado |

### Empuxo e muro de arrimo

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Rankine: Ka = tan²(45° − φ/2) e Kp = tan²(45° + φ/2); com terrapleno inclinado de β, K = cosβ·(cosβ ∓ √(cos²β − cos²φ))/(cosβ ± √(cos²β − cos²φ)) e resultante paralela ao terrapleno (Eh = E·cosβ, Ev = E·senβ) | Rankine (1857) | modelo clássico |
| Coulomb (ativo e passivo) com atrito solo-muro δ (padrão 2φ/3), inclinação α da face interna e terrapleno β; resultante inclinada de (90° − α) + δ em relação à horizontal no ativo e de (90° − α) − δ no passivo; solo sem coesão (o programa zera c nesta teoria) | Coulomb (1776) | modelo clássico |
| Repouso: K0 = 1 − senφ | Jáky (1944) | modelo clássico |
| Coeficientes conferidos por teste com valores de livro-texto: φ = 30° → Ka = 1/3, Kp = 3, K0 = 0,5; Rankine com β = 10° → Ka ≈ 0,350; Coulomb com δ = 20°, α = 90°, β = 0 → Ka ≈ 0,297. Não foram conferidos contra o texto de uma edição específica de livro | tests/empuxo.test.js | modelo clássico |
| Coesão: σh = K·(σv + q) − 2c√K (ativo) ou + 2c√K (passivo); a zona de tração (σh < 0) é desprezada, acima e abaixo do nível d'água, sem trinca de tração preenchida por água | Rankine; prática de projeto | premissa do programa |
| Água: abaixo do nível d'água o solo entra com γsub = γsat − 10 kN/m³ e o empuxo hidrostático (γw = 10 kN/m³) soma-se à parte | Hidrostática | modelo clássico |
| Subpressão na base: diagrama trapezoidal entre a pressão do lado do solo e a do lado do pé, sem redução por drenagem ou cortina | prática de projeto | premissa do programa |
| Estabilidade do muro (gravidade ou em L): peso do concreto e, no muro em L, do solo sobre o talão; empuxo passivo e solo diante do pé desprezados (a favor da segurança). No muro de gravidade com a face inclinada do lado do solo, o peso do solo sobre ela não entra | prática de projeto | premissa do programa |
| Muro em L com terrapleno inclinado: o empuxo é o do plano vertical no fim do talão, de altura H + talão·tgβ, e a cunha de solo acima do topo entra no peso | prática de projeto | premissa do programa |
| Sobrecarga sobre o talão: não conta a favor no tombamento e no deslizamento; na tensão do solo e na armadura da sapata vale a pior das situações, com e sem ela | prática de projeto | premissa do programa |
| Tombamento FS ≥ 2,0 e deslizamento FS ≥ 1,5. O fator 3,0 da capacidade de carga, ou o critério da NBR 6122, tem de estar na σadm informada | NBR 11682:2009, 7.3.7.2 e Tabela 4 | conferido |
| Atrito base-solo δb = 2φ/3 por padrão (editável, até φ), usado como tg δb no deslizamento | prática de projeto | a confirmar |
| Sobrecarga acidental mínima de 20 kPa (o programa só avisa quando q é menor) | NBR 11682:2009, 7.3.3 | conferido |
| Resultante da base no terço central (\|e\| ≤ B/6) e σmáx ≤ σadm, com a mesma conta de tensão das sapatas; a σadm é dado de entrada (não há verificação de capacidade de carga do solo) | NBR 11682:2009, 7.3.3.1 | conferido |
| Muro em L, por metro: flexão simples do núcleo, com ductilidade, e armadura mínima da Tabela 17.3 | NBR 6118:2026, 14.6.4.3, 17.2 e 17.3.5.2.1 | conferido |
| Muro em L: cortante sem armadura transversal, VRd1 com a armadura adotada, na face do fuste e no pé dele | NBR 6118:2026, 19.4.1 | conferido |
| Muro em L: γg no empuxo do solo e da água, γq no que a sobrecarga acrescenta; na sapata, o maior dos dois sobre o momento característico já equilibrado | NBR 6118:2026, 11.7 | premissa do programa |
| Muro em L: espaçamento principal até 20 cm e 2h, bitola até h/8, distribuição de pelo menos 20 % da principal, metade da mínima e 0,9 cm²/m, a cada 33 cm no máximo | NBR 6118:2026, 20.1 e Tabela 19.1 | conferido |
| Não verificados: estabilidade global (ruptura de talude), capacidade de carga do solo de fundação, recalques, abertura de fissura, armadura da face externa, juntas, drenagem e efeito sísmico | — | escopo (não verificado) |

### Incêndio (NBR 15200)

| Parâmetro | Item | Situação |
| --- | --- | --- |
| Vigas: largura mínima bmín e distância c1 do eixo da armadura ao paramento, por TRRF de 30, 60, 90, 120 e 180 min; Tabela 4 (vigas simplesmente apoiadas) e Tabela 5 (vigas contínuas ou de pórtico) | NBR 15200:2024, Tabelas 4 e 5 | conferido |
| Vigas: c1 interpolado linearmente entre os pares (b, c1) tabelados; abaixo do menor b da linha não há valor (reprova) | NBR 15200:2024, 8.2.1 | conferido |
| Vigas com uma camada de barras e largura até a da coluna 3 da Tabela 4 (coluna 2 da Tabela 5): a barra de canto fica 10 mm mais longe da face lateral, ou sobe uma bitola. O programa só avisa, porque a distância lateral não é dado de entrada | NBR 15200:2024, 8.2.2 | conferido |
| Lajes: espessura mínima e c1 por TRRF; Tabela 6 (simplesmente apoiadas, com c1 por razão entre vãos ≤ 1,5, ≤ 2 e > 2; com borda livre, a coluna de uma direção) e Tabela 7 (contínuas) | NBR 15200:2024, Tabelas 6 e 7 | conferido |
| Pilares com uma face exposta: bmín e c1 por TRRF | NBR 15200:2024, Tabela 12 | conferido |
| Pilares com mais de uma face exposta (método analítico): TRF = 120·(ΣR/120)^1,8, com R = Rμ + Ra + Rl + Rb + Rn (Rμ = 83(1 − μfi); Ra = 1,60(c1 − 30); Rl = 9,60(5 − ℓef,fi); Rb = 0,09·b' [40,5 se b' > 450 mm]; Rn = 12 se há mais de 4 barras). Só para nós fixos ou γz ≤ 1,30. A norma não usa a taxa mecânica de armadura ω do Eurocode 2 parte 1-2 | NBR 15200:2024, 8.3.2 | conferido |
| Método analítico: largura equivalente b' = 2Ac/(b + h), ou 1,2b com h > 1,5b, e limites de aplicação avisados pelo programa: As/Ac ≤ 4 %, 25 ≤ c1 ≤ 80 mm, b' ≥ 190 mm, ℓef,fi ≤ 6 m, e1 ≤ 0,15·b. A excentricidade e1 não fica abaixo da mínima da NBR 6118 (15 mm + 0,03·h), na maior das duas direções | NBR 15200:2024, 8.3.2 | conferido |
| Método analítico: ℓef,fi igual ao ℓe da temperatura ambiente. A norma aceita 0,5·ℓe nos andares intermediários e 0,7·ℓe no último, com γz ≤ 1,10 e pavimentos compartimentados; o programa não usa essa redução, a favor da segurança. Na seção circular, b é o lado do quadrado de mesma área | NBR 15200:2024, 8.3.2 | premissa do programa |
| Viga contínua com TRRF ≥ 90 min: a armadura negativa mínima até 0,3 do vão (8.2, junto da Tabela 5) não é verificada, só avisada | NBR 15200:2024, 8.2 | escopo (não verificado) |
| O TRRF é dado de entrada (não é determinado pelo programa); não há análise térmica nem verificação por métodos avançados | NBR 14432 | escopo (não verificado) |

