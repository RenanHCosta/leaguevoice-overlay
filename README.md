# League Voice Overlay

Overlay para Windows que mostra **quem está falando no voice do League of Legends**: ícone do campeão + nick (ou o nome do campeão, se o nick estiver oculto). Rust puro, um único `.exe`, sem injeção no jogo e sem leitura de tela.

## Como usar

```
cargo build --release
target\release\leaguevoice-overlay.exe
```

- O app fica no **ícone da bandeja** (perto do relógio). Cores: cinza = aguardando o cliente, azul = cliente conectado, verde = em partida, laranja = modo de teste.
- Botão direito no ícone: **Ajustes**, **Editar posição** (arrastar o bloco; Enter/Esc conclui; atalho global **Ctrl+Shift+O**), **Testar overlay**, **Iniciar com o Windows**, **Sair**. Clique duplo abre os ajustes.
- Ajustes: lado (esquerda/direita), altura (topo/centro/base), tamanho, opacidade, tempo que o cartão fica depois da fala, nick ou campeão, "só quem fala" ou "todos os aliados", mostrar você mesmo.
- Config salva em `%APPDATA%\leaguevoice-overlay\config.json`; ícones em cache em `%LOCALAPPDATA%\leaguevoice-overlay\cache`.
- Nicks em coreano, japonês, chinês e tailandês usam as fontes do Windows, carregadas só quando aparecem.
- O jogo precisa estar em **Sem bordas** ou **Janela**. Em tela cheia exclusiva nenhum overlay externo aparece; o app avisa quando detecta isso no `game.cfg`.

Flags de desenvolvimento: `--test` (dados simulados), `--settings` (abre os ajustes ao iniciar).

## De onde vem o sinal (Etapa 0, validada em dez/2026)

- `GET/WebSocket /lol-team-voice/v1/session` no League Client (LCU): `participants[].puuid`, `isSpeaking`, `energy`, `isMuted`. O evento chega pelo WebSocket na hora em que a fala começa e termina. `energy` só muda nessas transições, então não serve como medidor de volume.
- `puuid` → campeão: `/lol-gameflow/v1/session` (`gameData.teamOne/teamTwo[].puuid/championId`), funciona mesmo com nome oculto. `championId` → ícone via Data Dragon (`champion.json`, campo `key`).
- `puuid` → Riot ID: `/lol-summoner/v2/summoners/puuid/{puuid}`.
- Nomes e campeões da partida: Live Client Data API (`https://127.0.0.1:2999/liveclientdata/allgamedata`).
- O Riot Client também publica a mesma sessão em `/voice-chat/v4/sessions/league_of_legends/{id}` (não usado).

Validado só no modo treino (1 participante). Ainda falta confirmar numa partida com 5 aliados.

## Ferramenta de diagnóstico

`cargo run --bin lcu-spy` grava todos os eventos do LCU e do Riot Client em `spy-output/<hora>/` e destaca os de voice. ENTER marca um momento no log. A saída contém dados da conta, então não compartilhe.

## Estrutura

- `src/lcu.rs`: descoberta do cliente, HTTPS e WebSocket WAMP (biblioteca, usada também pelo `lcu-spy`)
- `src/game.rs`: estado do cliente/partida (thread)
- `src/voice.rs`: fonte de voice real (thread)
- `src/icons.rs`: Data Dragon + cache
- `src/app.rs`: overlay, edição de posição, janela de ajustes
- `src/tray.rs`: ícone da bandeja
- `src/win.rs`: click-through via Win32 (WS_EX_LAYERED + TRANSPARENT + NOACTIVATE, reaplicado a cada frame porque o winit sobrescreve)
