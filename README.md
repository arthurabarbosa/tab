# tab

Estabilidade e FPS para CS2 no Windows, num aplicativo nativo em Rust. O nome vem da tecla que abre o placar.

## O que tem

| Aba | Para quê |
| --- | --- |
| **Início** | Última partida, rating recente, treino e a sua mira, com o mapa ao fundo. Um botão para jogar. |
| **Otimização** | 32 ajustes do Windows em três perfis: Essencial, Equilibrado e Desempenho. Cada um diz em que mexe e em que não mexe. Dá para personalizar, ver o histórico e desfazer tudo. |
| **Vídeo** | A sua config do CS2 ao lado de quatro predefinições, com o peso de cada opção no FPS. Também inicialização, `tab.cfg` e cache de shaders. |
| **Pros** | Config de 31 profissionais em tabela, com data e fonte. Você escolhe o que copiar, e a sua fica guardada para voltar. Lê códigos de mira novos e antigos. |
| **Mira** | Prévia da mira, do HUD, do radar e da posição da arma em 11 mapas, com ou sem inimigo. Barrinhas como as do menu do jogo mudam tudo na hora, e dá para salvar no CS2 ou copiar os comandos. As imagens saem do CS2 instalado. |
| **FACEIT** | O que treinar primeiro, rating por partida, mapas para o veto, você contra a sala. Cada partida abre com raio-x, leitura, placar e demo. Precisa de uma chave gratuita da FACEIT, sua. |
| **Opções** | Tema, animações, bandeja e dados. |

Atalhos: `Ctrl+1` a `Ctrl+7` trocam de aba, `Ctrl+Tab` anda entre elas, `Ctrl+K` abre a lista de ajustes.

## Anticheat

O tab pode ficar aberto junto com o CS2 e o anticheat. Em qualquer situação:

- não abre o processo do CS2, não lê memória, não injeta, não desenha por cima e não simula teclado ou mouse;
- com um anticheat aberto, não abre nem muda a prioridade de outros programas;
- não instala driver nem serviço, e não usa a chave do Windows que depuradores também usam para o `cs2.exe`;
- o FPS vem do relatório que o próprio CS2 escreve no console, lido só depois que o jogo fecha.

`src/anticheat.rs` tem um teste que falha se alguém usar uma dessas técnicas. Nenhum programa pode garantir a decisão de um anticheat; a regra aqui é não usar nada que pareça cheat.

## Regras do projeto

- Guarda o valor original antes de mudar qualquer coisa. Se um passo falha, os anteriores voltam.
- Ao desfazer, não passa por cima do que outro programa mudou depois.
- Não desliga antivírus nem proteções do Windows.
- Roda sem administrador. Só pede permissão para os ajustes que exigem.

## Compilar

Precisa do Rust (toolchain `x86_64-pc-windows-gnu`) e do `windres` do MSYS2 no `PATH`.

```powershell
cargo build --release
cargo test
```

Para conferir o visual sem abrir janela, `--capturar` desenha todas as telas em PNG:

```powershell
cargo run --features captura -- --capturar fotos
```

## Por dentro

```
src/ajustes.rs   catálogo e motor: ligar, desligar, desfazer
src/placar.rs    diagnóstico da máquina
src/anticheat.rs o que o tab nunca faz
src/perfis.rs    os três perfis de otimização
src/turbo.rs     desfaz o botão de FPS das versões antigas
src/motor.rs     fio que espera o jogo
src/sessao.rs    o que muda durante a partida
src/medidor.rs   lê o relatório de FPS do CS2
src/cs2.rs       arquivos do jogo e da Steam
src/mira.rs      códigos de mira: ler, converter, escrever
src/visor.rs     desenho da mira em pixels do jogo e resoluções
src/quadro.rs    monta a prévia: cenário, inimigo, arma, HUD e mira
src/editor.rs    controles de mira, HUD e arma, e a gravação no CS2
src/vpk.rs       imagens e radares do CS2 instalado
src/pros.rs      configs de profissionais e a troca segura
src/rede.rs      pedidos HTTPS
src/faceit.rs    Data API da FACEIT
src/sala.rs      fotos, selos e MVP de quem jogou a partida
src/contas.rs    contas dos profissionais na FACEIT
src/demo.rs      espera a demo em Downloads e deixa pronta para o CS2
src/analise.rs   ratings, comparação com a sala, mapas e o que treinar
src/partida.rs   leitura de uma partida só
src/treino.rs    treino em andamento
src/tela.rs      liga a interface ao motor; `src/tela/previa.rs` cuida da aba Mira
ui/              interface em Slint
```

O que tem medição publicada no CS2 aparece como "medido no CS2", com o número. Isso inclui dizer quando não rende: o plano de alto desempenho saiu do Equilibrado porque o teste não mostrou ganho.

Para criar um ajuste, acrescente um item em `CATALOGO`, no `src/ajustes.rs`. O `nivel` diz a partir de qual perfil ele entra. A tela, o histórico e o desfazer já funcionam com ele.

Fora do catálogo, de propósito: `Win32PrioritySeparation` (o valor recomendado por aí já é o padrão), `NetworkThrottlingIndex` e Nagle (não afetam o CS2) e qualquer proteção do Windows, que os anticheats exigem.

Seus dados ficam em `%APPDATA%\tab`. A chave da FACEIT é cifrada com a sua conta do Windows.

## Fontes

- Configs de pros: [CSDB.gg](https://csdb.gg/players/), uma página por jogador, com a data da revisão em `src/pros.rs`. Os termos do site pedem link e não permitem copiar a base inteira.
- Formato dos códigos de mira: [akiver/csgo-sharecode](https://github.com/akiver/csgo-sharecode/blob/main/doc/code_layout.md).
- Prévia da mira: mapas, radares, inimigo, cores e medidas do HUD são lidos ou copiados dos arquivos do CS2 instalado. `ui/ak.png`, `ui/hud.png`, `ui/boneco.png` e `ui/cenarios.png` (o cenário atrás do inimigo, refeito) são recortes de capturas do jogo (arte da Valve); veja se pode usá-los antes de distribuir o app.
- Letra: [Onest](https://github.com/google/fonts/tree/main/ofl/onest), licença OFL em `ui/fontes/OFL.txt`. `ui/fontes/tabular.py` deixa os números com a mesma largura; `OnestNum.ttf` é a original, para os números grandes.
- Ratings: nem a FACEIT nem a HLTV publicam a fórmula, e a API da FACEIT não entrega o rating dela. Os dois números são estimativas feitas em `src/analise.rs`, com 1.00 na média, e a tela diz isso.
- Medições de FPS: [9Erza/CS2-Optimization-Guide](https://github.com/9Erza/CS2-Optimization-Guide) (7800X3D e RX 9070 XT, três voltas por teste); gravação da Steam por Thour ([1](https://x.com/ThourCS2/status/1806271762025308253), [2](https://x.com/ThourCS2/status/1847918428457197686)); Integridade de memória também na [XDA](https://www.xda-developers.com/windows-11-is-flipping-a-hidden-setting-next-month-that-costs-gamers-real-performance-heres-how-much/); custo do relógio na [documentação da Microsoft](https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps).
- Radar: tamanho, zoom e enquadramento medidos numa captura do jogo; escala de cada mapa e bombsites vêm de `resource/overviews`, no CS2 instalado.
- MVP: o maior rating da sala, na estimativa escolhida (FACEIT ou HLTV 3.0). No empate, quem venceu. Pode ser outro nome no site, que usa o rating oficial. Fotos, verificado, Plus e Premium vêm da Data API.
- Demos: a [Downloads API](https://docs.faceit.com/getting-started/Guides/download-api/) da FACEIT só atende apps aprovados e não aceita pedidos novos. Por isso o tab abre a página da partida e cuida do arquivo depois que ele chega.
- FACEIT não informa KAST nem trade kills: o painel mostra sobrevivência e MVPs no lugar.
- Animações: `Entrada` (o que chega), `Conta` (número que corre) e `Gaveta` (faixa que abre) em `ui/pecas.slint`; durações e curvas em `ui/tema.slint`. Tudo desliga em Opções.

A interface usa [Slint](https://slint.dev). Para distribuir sem abrir o código, a licença gratuita dele pede o componente `AboutSlint` no app ou o selo no site.
