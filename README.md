<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/logo-claro.svg">
    <img src="docs/logo-escuro.svg" height="110" alt="Logo do tab">
  </picture>
</p>

<h1 align="center">tab</h1>

<p align="center">Otimiza o PC para CS2, analisa suas partidas da <b>FACEIT</b> e mostra sua <b>mira</b> nos mapas.</p>

<p align="center"><img src="docs/inicio.png" alt="Tela inicial do tab"></p>

## Aviso

Por transparência: este app foi desenvolvido com grande auxílio de ferramentas de IA, para fins de estudo e uso pessoal. Não há intenção de comercializá-lo.

## Por que fiz

Vi no Twitter alguns aplicativos de otimização para Windows e CS2 e fiquei interessado, porque jogo regularmente. O problema é que o código era fechado, e eu não queria dar acesso ao meu computador sem saber o que o app fazia por baixo dos panos. Então fiz o meu, com o código aberto.

## O que tem

### Otimização

![Perfis de otimização](docs/otimizacao.png)

32 ajustes do Windows em três perfis: Essencial, Equilibrado e Desempenho. Cada ajuste explica o que muda e pode ser desfeito.

### Vídeo

![Configurações de vídeo lado a lado](docs/video.png)

Compara sua config com quatro predefinições e mostra quanto cada opção custa de FPS.

### Mira

![Prévia da mira na Inferno](docs/mira.png)

Prévia da mira, do HUD, do radar e do viewmodel em 11 mapas, na sua resolução. Dá para salvar direto no CS2 ou copiar o código.

### FACEIT

![Visão geral da FACEIT](docs/faceit.png)

![Uma partida aberta](docs/partida.png)

Compara suas partidas com a sua média e com o resto da sala. Mostra o que treinar, quais mapas jogar ou vetar e o MVP de cada partida.

### Pros

Mira, sensibilidade e vídeo de 31 jogadores. Sua config fica guardada para você voltar quando quiser.

### Demos dos pros

![Cards dos pros na aba FACEIT](docs/pros-faceit.png)

Cada card abre o histórico de partidas do jogador na FACEIT. Escolha uma partida e baixe a demo por lá. A FACEIT guarda as demos por 30 dias.

A demo vem compactada (`.dem.zst`). Para não extrair na mão, use a extensão [FaceIT Demo Auto Manager](https://chromewebstore.google.com/detail/faceit-demo-auto-manager/jhlopmhmnaopgekfhekbinmdbdbopihi), para Chrome e Edge. Ela coloca a demo na pasta do CS2 e copia o comando `playdemo`: é só colar no console. A extensão é de outro desenvolvedor e pede um app auxiliar no Windows.

Nas suas partidas, o botão **Baixar demo** do tab já faz a extração.

## Como usar

1. Baixe o `tab.exe` em Releases e abra. Não precisa instalar. O Windows pode mostrar um aviso, porque o app não é assinado.
2. Para a aba FACEIT, crie um app em [developers.faceit.com](https://developers.faceit.com/), gere uma chave *Server side* (gratuita) e cole no tab.
3. Na aba Pros, digite o DPI do seu mouse. O Windows e o CS2 não informam esse valor.

## Dá ban?

O tab não lê a memória do CS2, não injeta nada, não desenha por cima do jogo e não controla mouse ou teclado. Um teste em `src/anticheat.rs` falha se algo assim entrar no código.

Mesmo assim, a decisão é do anticheat. Não me responsabilizo por nada: use por sua conta e risco.

## Detalhes técnicos

- **Interface:** Rust com [Slint](https://slint.dev), desenhada pela CPU para deixar a placa de vídeo com o jogo.
- **Mapas:** as fotos e os radares são lidos dos arquivos do CS2 instalado (VPK).
- **Desfazer:** o valor original é salvo antes de cada mudança. Se algo falhar no meio, tudo volta.
- **Rating:** é uma estimativa. A API da FACEIT não entrega o rating oficial, então o número e o MVP podem ser diferentes dos do site.
- **Demos:** a FACEIT só libera download direto para apps aprovados. O tab abre a página, espera o arquivo chegar em Downloads e extrai para a pasta do CS2.
- **Dados:** ficam em `%APPDATA%\tab`, com a chave da FACEIT criptografada.

## Arquitetura

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/arquitetura-claro.png">
    <img src="docs/arquitetura-escuro.png" alt="Diagrama do tab: as telas em Slint falam com o tela.rs, que usa os módulos de jogo, otimização, vídeo e pros, mira e FACEIT. Eles acessam o Windows, os arquivos do CS2 e a internet.">
  </picture>
</p>

```text
tab/
├── src/
│   ├── main.rs             # Abre a janela e o fio que espera o jogo
│   ├── tela.rs             # Liga as telas aos módulos
│   ├── tela/previa.rs      # Aba Mira: prévia e editor
│   ├── config.rs           # Preferências de quem usa
│   │
│   ├── ajustes.rs          # Os 32 ajustes do Windows, com desfazer
│   ├── perfis.rs           # Essencial, Equilibrado e Desempenho
│   ├── energia.rs          # Planos de energia
│   ├── placar.rs           # O que segura o FPS e o tab não muda sozinho
│   ├── sistema.rs          # Peças do PC
│   │
│   ├── motor.rs            # Espera o CS2 abrir e fechar
│   ├── sessao.rs           # O que muda durante o jogo e volta depois
│   ├── medidor.rs          # FPS que o CS2 escreve no console
│   │
│   ├── cs2.rs              # Vídeo, inicialização e cfg do CS2
│   ├── pros.rs             # Configs dos pros e a troca com a sua
│   ├── mira.rs             # Códigos de mira
│   ├── editor.rs           # Controles de mira, HUD e arma
│   ├── visor.rs            # Como a mira aparece em cada resolução
│   ├── quadro.rs           # Monta a imagem da prévia
│   ├── vpk.rs              # Lê as imagens do CS2 instalado
│   │
│   ├── faceit.rs           # API da FACEIT
│   ├── analise.rs          # O que as partidas dizem e o que treinar
│   ├── partida.rs          # Resumo de uma partida
│   ├── sala.rs             # Jogadores da partida e MVP
│   ├── treino.rs           # Acompanha o ponto em treino
│   ├── demo.rs             # Baixa e extrai a demo
│   ├── contas.rs           # Cards dos pros
│   │
│   ├── win.rs              # Acesso ao Windows
│   ├── rede.rs             # Pedidos HTTPS
│   ├── anticheat.rs        # Testes que barram código parecido com cheat
│   └── captura.rs          # Desenha as telas em PNG (só desenvolvimento)
├── ui/
│   ├── app.slint           # Janela e navegação
│   ├── inicio.slint        # Início
│   ├── paginas.slint       # Otimização, Vídeo e Opções
│   ├── pros.slint          # Pros
│   ├── mira.slint          # Mira
│   ├── faceit.slint        # FACEIT
│   ├── pecas.slint         # Botões, cards e outras peças
│   ├── tema.slint          # Cores e animações
│   ├── dados.slint         # Dados trocados com o Rust
│   └── fontes/             # Onest
├── docs/                   # Imagens deste README
└── build.rs                # Compila a interface e inclui o ícone
```

## Como compilar

Instale o [Rust](https://rustup.rs/) e escolha a toolchain GNU:

```powershell
rustup default stable-x86_64-pc-windows-gnu
```

Instale o [MSYS2](https://www.msys2.org/) e, no terminal UCRT64, rode:

```bash
pacman -S mingw-w64-ucrt-x86_64-gcc
```

No PowerShell, dentro da pasta do projeto:

```powershell
$env:Path = "C:\msys64\ucrt64\bin;$env:Path"
```

```powershell
cargo build --release
```

O executável sai em `target\release\tab.exe`. Para rodar os testes, use `cargo test`.

## Licença

O código está sob a licença [MIT](LICENSE). Fotos, marcas e imagens de terceiros não fazem parte dela: veja o [NOTICE.md](NOTICE.md).

<a href="https://slint.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg">
    <img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="60" alt="Feito com Slint">
  </picture>
</a>
