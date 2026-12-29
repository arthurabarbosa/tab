# tab

![Tela inicial do tab](docs/inicio.png)

Um app para Windows que junta num lugar só o que costuma ficar espalhado para quem joga CS2: ajustes do Windows, config de vídeo, mira, configs de pros e estatísticas da FACEIT.

É um executável só, escrito em Rust. O nome vem da tecla que abre o placar.

## Por que fazer isso

Eu queria o máximo de FPS e, principalmente, FPS estável. Quem procura isso acaba em listas de "50 ajustes para CS2" que mandam mexer no registro sem dizer o que cada coisa faz, se alguém mediu ou como voltar atrás. Boa parte não muda nada. Algumas desligam proteções que o próprio anticheat exige.

Então o tab segue três regras:

- cada ajuste explica o que muda e pode ser desfeito;
- se existe teste no CS2, o número aparece. Se não existe, a tela também diz;
- nada de desligar antivírus ou proteção do Windows.

O resto veio do uso. Eu queria comparar minha config com a dos pros, ver a mira no mapa sem abrir o jogo e entender por que perdi uma partida sem ficar olhando só para o K/D.

## O que ele faz

### Otimização

![Perfis de otimização](docs/otimizacao.png)

São 32 ajustes, divididos em três perfis. O Essencial só mexe no que você não vai notar. O Desempenho vai atrás de tudo, e o PC esquenta e gasta mais por isso. Também dá para escolher um por um.

### Vídeo

![Comparação de configurações de vídeo](docs/video.png)

Sua config ao lado de quatro predefinições, com o custo em FPS de cada opção.

### Mira

![Prévia da mira na Overpass](docs/mira.png)

Mostra a mira, o HUD, o radar e a posição da arma em 11 mapas, na sua resolução. As fotos dos mapas saem do CS2 instalado no seu PC. Depois é só salvar no jogo ou copiar o código.

### FACEIT

![Visão geral da FACEIT](docs/faceit.png)

![Análise de uma partida](docs/partida.png)

Lê suas partidas pela API oficial e compara você com os outros nove da sala e com o seu próprio normal. Daí saem as sugestões de treino, os mapas para jogar ou vetar e a leitura de cada partida. Precisa de uma chave gratuita, criada por você.

### Pros

Mira, sensibilidade e vídeo de 31 jogadores. Antes de copiar qualquer coisa, o tab guarda a sua config para você poder voltar.

*Os nomes e números da FACEIT nas imagens são fictícios.*

## Como usar

Baixe o `tab.exe` em Releases e abra. Não tem instalador.

O executável não é assinado, então o Windows pode reclamar na primeira vez. Se preferir não confiar em mim, o código está aqui e as instruções para compilar vêm logo abaixo.

Para usar a aba FACEIT, crie um app em [developers.faceit.com](https://developers.faceit.com/), gere uma chave do tipo *Server side* e cole no tab. O DPI do mouse você digita na aba Pros, porque nem o Windows nem o CS2 informam esse valor.

## E o anticheat?

O tab não abre o processo do CS2, não lê a memória dele, não injeta nada, não desenha por cima do jogo e não simula mouse nem teclado. O FPS vem do relatório que o próprio jogo escreve no console, lido depois que ele fecha.

Há um teste que varre o código e falha se alguma dessas técnicas aparecer (`src/anticheat.rs`). Ainda assim, não tenho como garantir o que um anticheat vai decidir.

## Por dentro

**Interface.** Feita em [Slint](https://slint.dev) e desenhada pela CPU, sem usar a placa de vídeo, que já tem trabalho com o jogo. O preço é que o renderizador não suaviza imagens reduzidas nem recortes redondos. As fotos ficavam serrilhadas, então o tab as prepara antes, no tamanho exato em que vão aparecer.

**Desfazer.** O valor original é gravado antes de qualquer mudança. Se um passo falha no meio, os anteriores voltam. Se outro programa mexeu no mesmo valor depois, o tab não passa por cima.

**Prévia da mira.** O tab abre o pacote de arquivos do CS2 (VPK), tira dali as fotos e os radares e redesenha a mira com as contas do jogo, incluindo resolução esticada. O inimigo só aparece em fotos nas quais marquei um lugar com chão. A primeira versão colava o boneco no centro da tela, e na Cobblestone ele voava.

**Rating.** Nem a FACEIT nem a HLTV publicam a fórmula completa, e a API não entrega o rating oficial. Os dois números do tab são estimativas, com 1.00 na média. O MVP é o maior rating da sala nessa conta e pode ser diferente do que aparece no site.

**Demos.** A API de download da FACEIT só atende apps aprovados. O tab abre a página da partida, espera o arquivo cair em Downloads e o deixa descompactado na pasta do CS2.

**Seus dados.** Ficam em `%APPDATA%\tab`. A chave da FACEIT é cifrada pelo Windows com a sua conta e só é enviada para a FACEIT.

O que ficou de fora de propósito: `Win32PrioritySeparation` (o valor que recomendam já é o padrão), `NetworkThrottlingIndex` e Nagle (não afetam o CS2). O plano de alto desempenho saiu do perfil Equilibrado porque, no teste que encontrei, não rendeu nada.

## Compilar

Você precisa do Windows 64 bits e de:

1. [Rust](https://rustup.rs/), com a toolchain GNU:

   ```powershell
   rustup default stable-x86_64-pc-windows-gnu
   ```

2. [MSYS2](https://www.msys2.org/). No terminal **UCRT64** dele, instale o compilador, que traz o `windres` (usado para pôr o ícone no executável):

   ```bash
   pacman -S mingw-w64-ucrt-x86_64-gcc
   ```

3. `C:\msys64\ucrt64\bin` no `PATH`. Só para a janela atual do PowerShell:

   ```powershell
   $env:Path = "C:\msys64\ucrt64\bin;$env:Path"
   ```

Na pasta do projeto:

```powershell
cargo build --release
```

O resultado fica em `target\release\tab.exe`. Para rodar os testes:

```powershell
cargo test
```

As telas também podem ser desenhadas em PNG, sem abrir janela. Foi assim que fiz as imagens deste README:

```powershell
cargo run --features captura -- --capturar fotos
```

Para acrescentar um ajuste, comece pelo `CATALOGO` em `src/ajustes.rs`. A tela, o histórico e o desfazer já funcionam a partir dele.

## Fontes

**Desempenho**
- [CS2 Optimization Guide](https://github.com/9Erza/CS2-Optimization-Guide), do 9Erza: a maior parte dos custos de vídeo e dos testes do Windows. Foram feitos num Ryzen 7 7800X3D com RX 9070 XT, então espere números diferentes no seu PC.
- Testes do Thour sobre a gravação da Steam: [primeiro](https://x.com/ThourCS2/status/1806271762025308253) e [segundo](https://x.com/ThourCS2/status/1847918428457197686).
- [XDA](https://www.xda-developers.com/windows-11-is-flipping-a-hidden-setting-next-month-that-costs-gamers-real-performance-heres-how-much/), sobre a Integridade de memória.
- [Documentação da Microsoft](https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps), sobre os relógios do sistema.

**CS2 e FACEIT**
- [CSDB.gg](https://csdb.gg/players/): configs dos pros. O link e a data de cada uma estão em `src/pros.rs`.
- [akiver/csgo-sharecode](https://github.com/akiver/csgo-sharecode/blob/main/doc/code_layout.md): formato dos códigos de mira.
- [FACEIT Data API](https://docs.faceit.com/docs/data-api/): partidas e perfis.

**Visual**
- Fonte [Onest](https://github.com/google/fonts/tree/main/ofl/onest), com licença OFL em `ui/fontes/OFL.txt`.
- As fotos em `ui/pros` são da HLTV. Os recortes de arma, HUD, inimigo e cenário em `ui/` vêm de capturas do CS2 e pertencem à Valve.

Projeto independente, sem ligação com Valve, FACEIT ou HLTV.
