# tab

![Tela inicial do tab](docs/inicio.png)

Estava scrollando o twitter quando me deparei com aplicativos de otimização para o Windows e CS2. Fiquei interessado na hora, porque é um jogo que eu gosto muito e jogo regularmente. Mas tinha um problema: o código era fechado, e não queria permitir que um app acessasse meu computador sem que eu ao menos soubesse o que ele estava fazendo por baixo dos panos.

Foi aí que eu pensei: "espera, posso fazer isso em pouquíssimo tempo com as ferramentas que tenho".

Daí surgiu o tab: um app para Windows que otimiza o PC para CS2, analisa suas partidas da FACEIT e permite personalização e visualização de mira, viewmodel, HUD, e muito mais.

## O que tem dentro

### Otimização

![Perfis de otimização](docs/otimizacao.png)

32 ajustes do Windows em três perfis. O Essencial você liga e esquece. O Desempenho vai no limite, usando o máximo da capacidade do seu PC. Cada ajuste diz o que muda, e dá para desfazer qualquer um.

### Vídeo

![Configurações de vídeo lado a lado](docs/video.png)

Sua config do lado de quatro prontas, com quanto cada opção costuma custar de FPS.

### Mira

![Prévia da mira na Inferno](docs/mira.png)

Dá para testar mira, HUD, radar e posição da arma em 11 mapas sem abrir o jogo, já na sua resolução esticada. Gostou? Salva direto no CS2 ou copia o código.

### FACEIT

![Visão geral da FACEIT](docs/faceit.png)

![Uma partida aberta](docs/partida.png)

Puxa seu histórico de partidas e compara com o que você costuma fazer e com o resto da sala. Serve para descobrir coisas como "perco quase todo primeiro duelo", que o K/D sozinho não mostra.

### Pros

Mira, sensibilidade e vídeo de 31 jogadores. Sua config é salva antes da troca, então pode copiar a do donk, jogar mal igual e voltar para a sua.

### Demos dos pros

![Cards dos pros na aba FACEIT](docs/pros-faceit.png)

Dentro da aba FACEIT tem uma página com nove pros (donk, ZywOo, m0NESY e companhia). Você clica no card e cai direto no histórico de partidas dele na FACEIT. É só escolher uma partida, baixar a demo e ver como ele joga aquele mapa. Conferi as contas uma por uma, porque o que mais tem é perfil falso com nome de pro.

O chato é o que vem depois: a demo chega compactada (`.dem.zst`) e precisa ser extraída, ir para a pasta certa e ser aberta pelo console. Para pular isso, dá para usar a extensão [FaceIT Demo Auto Manager](https://chromewebstore.google.com/detail/faceit-demo-auto-manager/jhlopmhmnaopgekfhekbinmdbdbopihi), do vdmk21. Ela extrai a demo na pasta do CS2, coloca um nome que dá para entender e copia o comando `playdemo`. Aí é só colar no console e assistir. Funciona no Chrome e no Edge e pede um programinha auxiliar, que ela mesma indica. Não é minha nem faz parte do tab.

Nas suas próprias partidas não precisa de nada disso, porque o botão **Baixar demo** do tab já faz a extração. Só não demore: a FACEIT guarda cada demo por 30 dias.

## Como usar

Baixe o `tab.exe` em Releases e abra. O Windows provavelmente vai reclamar, porque o programa não é assinado. Se ficar na dúvida, compile você mesmo; está explicado ali embaixo.

A parte da FACEIT precisa de uma chave de API, que é de graça. Entre em [developers.faceit.com](https://developers.faceit.com/), crie um app, gere uma chave *Server side* e cole no tab.

O DPI do mouse você precisa digitar na aba Pros. O Windows não informa e o CS2 também não.

## Dá ban?

Fiz tudo para não dar motivo. O tab não encosta no processo do CS2: não lê memória, não injeta nada, não desenha por cima da tela e não mexe no seu mouse ou teclado. Tem um teste em `src/anticheat.rs` que quebra se alguém colocar uma dessas coisas no código.

Mas quem decide é o anticheat, não eu. Por isso, não me responsabilizo por nada. Use por sua conta e risco.

## Detalhes técnicos

É Rust com [Slint](https://slint.dev). A interface é desenhada pela CPU para deixar a placa de vídeo com o jogo. Isso me deu trabalho com as fotos, que saíam todas serrilhadas, porque esse modo do Slint não suaviza imagem reduzida. Acabei redimensionando cada uma antes, no tamanho exato em que ela aparece.

As imagens dos mapas não vêm com o app. Ele abre os arquivos do CS2 instalado (os VPK) e tira de lá as fotos e os radares. O inimigo foi mais chato: na primeira versão ele ficava sempre no meio da tela. Hoje cada foto tem um lugar marcado à mão.

Antes de mudar qualquer coisa no Windows, o valor antigo vai para o disco. Se der erro no meio, volta tudo. E se outro programa mexer na mesma opção depois, o tab deixa como está.

O rating é uma estimativa. A FACEIT não entrega o dela pela API, e nem ela nem a HLTV divulgam a conta inteira. Então o número, e às vezes o MVP, pode não bater com o site.

As demos também têm um porém: a FACEIT só libera download direto para apps aprovados. O tab abre a página, você clica em baixar, e ele descompacta e coloca na pasta certa.

Seus dados ficam em `%APPDATA%\tab`, com a chave da FACEIT criptografada.

Se sentir falta de algum ajuste famoso, como `NetworkThrottlingIndex` ou desligar o Nagle, é de propósito: não fazem diferença no CS2.

## Compilando

Precisa do [Rust](https://rustup.rs/) com a toolchain GNU:

```powershell
rustup default stable-x86_64-pc-windows-gnu
```

E do [MSYS2](https://www.msys2.org/), por causa do `windres`, que coloca o ícone no exe. No terminal UCRT64:

```bash
pacman -S mingw-w64-ucrt-x86_64-gcc
```

Depois, no PowerShell, dentro da pasta do projeto:

```powershell
$env:Path = "C:\msys64\ucrt64\bin;$env:Path"
```

```powershell
cargo build --release
```

O exe sai em `target\release`. Os testes rodam com `cargo test`.

Tem também um modo que desenha todas as telas em PNG sem abrir o app, que é de onde vieram os prints daqui:

```powershell
cargo run --features captura -- --capturar fotos
```

Para criar um ajuste novo, adicione no `CATALOGO`, em `src/ajustes.rs`. A tela e o desfazer se viram sozinhos.

## De onde vieram as coisas

- Custo das opções de vídeo e boa parte dos testes de Windows: [guia do 9Erza](https://github.com/9Erza/CS2-Optimization-Guide).
- Gravação da Steam: testes do Thour ([1](https://x.com/ThourCS2/status/1806271762025308253), [2](https://x.com/ThourCS2/status/1847918428457197686)).
- Integridade de memória: [XDA](https://www.xda-developers.com/windows-11-is-flipping-a-hidden-setting-next-month-that-costs-gamers-real-performance-heres-how-much/).
- Relógios do Windows: [Microsoft](https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps).
- Configs dos pros: [CSDB.gg](https://csdb.gg/players/), com link e data de cada uma em `src/pros.rs`.
- Código de mira: [akiver/csgo-sharecode](https://github.com/akiver/csgo-sharecode/blob/main/doc/code_layout.md).
- Partidas: [FACEIT Data API](https://docs.faceit.com/docs/data-api/).
- Letra: [Onest](https://github.com/google/fonts/tree/main/ofl/onest), licença OFL.
- As fotos dos pros são da HLTV, e a arma, o HUD e o boneco da prévia são do CS2 (Valve). Não são meus, e o tab não tem ligação com nenhuma dessas empresas.
