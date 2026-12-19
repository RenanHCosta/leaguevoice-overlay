<p align="center">
  <img src="assets/icon.png" width="96" alt="League Voice Overlay icon">
</p>

<h1 align="center">League Voice Overlay</h1>

<p align="center">
  See <b>who is talking</b> in League of Legends Team Voice at a glance: champion icon + Riot ID, in a clean overlay on the side of your screen.<br>
  <a href="https://github.com/RenanHCosta/leaguevoice-overlay/releases/latest"><b>Download</b></a> ·
  <a href="#português">Português</a>
</p>

<p align="center">
  <img src="docs/screenshot.png" width="720" alt="Overlay on the left side of the game showing three allies, two of them talking">
</p>

## Why

In-game Team Voice only lights up the ally portrait of whoever is talking, which is easy to miss in a fight. League Voice Overlay shows a clear list instead: who is talking right now, with their champion icon and name.

## Download

Get the latest version from [Releases](https://github.com/RenanHCosta/leaguevoice-overlay/releases/latest):

- **Installer** (`...-setup.exe`): Start menu shortcut, optional "Start with Windows", uninstaller. No admin rights needed.
- **Portable** (`...-portable.zip`): a single `.exe`, nothing to install.

Windows 10/11 (64-bit). Windows SmartScreen may warn because the app isn't code-signed yet: click **More info → Run anyway**.

## How to use

1. Set the game to **Borderless** or **Windowed** (Settings → Video → Window Mode). Fullscreen doesn't allow overlays.
2. Run the app. It lives in the **system tray** (next to the clock) and shows up by itself when a game starts.
3. Right-click the tray icon for:
   - **Settings**: side (left/right), height (top/center/bottom), size, opacity, how long a card stays after someone stops talking, Riot ID or champion name, "only who's talking" or "all allies", show yourself, language.
   - **Edit position**: drag the overlay anywhere. Shortcut: **Ctrl+Shift+O**, also during a game.
   - **Test overlay**: preview with fake data, no game needed.
   - **Start with Windows**, **Quit**.

The tray icon color tells you the status: gray = waiting for the League client, blue = client connected, green = in game, orange = test mode.

## Is it safe?

- It only **reads** the League client's local API (the same one the client itself uses) and the official Live Client Data API.
- It does **not** read game memory, inject anything into the game, simulate input or modify game files.
- It never looks up anyone's name on its own: names come only from the game's own match data, and champion names are shown when a name is missing. You can also switch to champion names only.
- Internet access is limited to downloading champion icons from Riot's Data Dragon CDN and checking GitHub for a new release (at startup and every 6 hours; it only reads the latest version number and never downloads or installs anything by itself). No telemetry, no accounts.
- The source is all here, and every release is built by GitHub Actions from this repository. `SHA256SUMS.txt` is attached to each release.

As with any third-party app, use it at your own risk.

## Build from source

Requires Rust (stable, MSVC toolchain) on Windows.

```
cargo build --release
target\release\leaguevoice-overlay.exe
```

Developer flags: `--test` (fake data) and `--settings` (opens settings on start). The `lcu-spy` binary (`cargo run --bin lcu-spy`) logs client API events and was used to find the voice signal. Its output contains account data, so don't share it.

How it works:
- `/lol-team-voice/v1/session` (local client API, WebSocket) reports each participant's `isSpeaking` the moment they start and stop talking.
- `/lol-gameflow/v1/session` maps each voice participant to their champion.
- The Live Client Data API (`127.0.0.1:2999`) provides the allies' champions and names as shown in game.
- Rendering uses [egui](https://github.com/emilk/egui) in a transparent, click-through, always-on-top window.

## Português

**League Voice Overlay** mostra quem está falando no voice do time do LoL, com o ícone do campeão e o Riot ID, num overlay ao lado da tela.

- **Download:** baixe o instalador ou a versão portátil em [Releases](https://github.com/RenanHCosta/leaguevoice-overlay/releases/latest).
- **Uso:** deixe o jogo em **Sem bordas** ou **Janela**, abra o app e use o ícone na bandeja (perto do relógio). O botão direito abre Ajustes, Editar posição (**Ctrl+Shift+O**), Testar overlay, Iniciar com o Windows e Sair. A interface muda para português sozinha se o Windows estiver em português.
- **Segurança:** só lê a API local do cliente. Não lê a memória do jogo, não injeta nada e não simula teclas. Nunca busca o nome de ninguém por conta própria, e mostra o campeão quando o nome não aparece.
- **Atualizações:** o app verifica no GitHub se há versão nova (ao abrir e a cada 6 horas) e avisa na bandeja. Ele não baixa nem instala nada sozinho.
- **Aviso do SmartScreen:** acontece porque o app ainda não tem assinatura digital. Clique em **Mais informações → Executar assim mesmo**.

## License

[MIT](LICENSE)

---

League Voice Overlay isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
