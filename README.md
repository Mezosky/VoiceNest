<p align="center">
  <img src="docs/icon.png" width="112" alt="VoiceNest icon: two birds perched on a nest, facing each other">
</p>

<h1 align="center">VoiceNest</h1>

<p align="center">Voice rooms and chat for people on the same local network. No accounts, no servers, no internet.</p>

<p align="center">
  <img src="docs/room.png" width="760" alt="A VoiceNest room: five people, one of them speaking, and the room chat">
</p>

## Why this exists

You are at a LAN party. Everyone is in the same house, on the same switch, wearing headsets so the game sounds right. Your friend is three metres away and you cannot hear a word they say.

So you all join a voice call. Your voice now leaves the room, travels to a data centre in another country, and comes back to the person sitting next to you, a little late and a little compressed. It needs an account each, an internet connection that the eight of you are already using to download a 60 GB patch, and somebody to remember the invite link. When the router drops the uplink, the call dies even though every PC can still see every other PC.

The traditional fixes are not better. Shouting works until the neighbours object. Taking one ear off the headset works until someone gets flanked from that side. Old-school LAN voice tools want a dedicated server, a port forward and a config file.

VoiceNest does the obvious thing instead: one PC opens a room, the others see it appear and click it. Audio goes straight across the LAN in 5 ms frames. That is the whole product.

## What you get

- **Rooms that find themselves.** Open rooms show up in the sidebar of every PC on the network. Up to eight people per room.
- **Low-latency voice.** Uncompressed 48 kHz audio in 5 ms frames, with a 5, 10 or 20 ms playback buffer depending on your network.
- **Room chat with history.** Text travels over the same connection as voice. Latecomers get the last 200 messages.
- **Notifications.** When someone writes while you are in the game, a small card pops up in the corner of the screen with who wrote and what they said. Click it to open VoiceNest. There is also an unread counter in the sidebar and a flashing taskbar button.
- **Per-person volume.** Click an avatar to turn someone up or down, just for you.
- **Room key and kick.** The host can set a key when opening a room, and can remove someone from it.
- **Saved rooms.** Star a room you joined and it stays in the sidebar for next time.
- **Profile photos.** Pick a picture and everyone in the room sees it instead of your initial.
- **Stays out of the way.** Minimise it and it moves to the system tray while the call continues. Ctrl+M mutes.
- **Two birds.** When the app opens, one of them sings to the other. Click to skip it.

<p align="center">
  <img src="docs/splash.gif" width="300" alt="Opening animation: two birds rise from the nest and one sings to the other">
  <img src="docs/lobby.png" width="460" alt="The start screen with Create room and Join by IP">
</p>

The interface is in Spanish. The labels quoted below are the ones you will see on screen.

## Get it

VoiceNest runs on Windows 10 and 11, x64.

**From a release.** Download `VoiceNest-Setup-x64.exe` from the [latest release](https://github.com/Mezosky/VoiceNest/releases/latest) and run it.

**Updates.** When VoiceNest opens it asks GitHub which release is the latest. If yours is older, a small *Actualizar a vX.Y.Z* line appears at the bottom of the sidebar: one click downloads the installer, installs it silently and reopens the app. Without internet nothing happens and the app works as usual. This is the only connection VoiceNest makes outside your network, and it sends nothing about you. Everyone in a room should be on the same version.

Publishing a release with a new `vX.Y.Z` tag is all it takes to ship an update: CI builds that tag, stamps the version into the app and attaches the installer.

**From GitHub Actions.** Open the **Actions** tab, pick the latest **VoiceNest para Windows** run and download the **VoiceNest-Windows-x64** artifact. It contains `VoiceNest-Setup-x64.exe`.

**From source.** You need:

1. Visual Studio Build Tools 2022 with the **Desktop development with C++** workload and the Windows SDK.
2. [Stable Rust](https://rustup.rs/) with the `stable-x86_64-pc-windows-msvc` toolchain.
3. [Inno Setup 6](https://jrsoftware.org/isdl.php), version 6.3 or later.

Then, in PowerShell, from the folder that contains `Cargo.toml`:

```powershell
.\build-windows.ps1
```

The script resolves dependencies, runs the tests, builds in release mode and packages `dist/VoiceNest-Setup-x64.exe`. It generates `Cargo.lock` on the first run; keep that file to repeat the same dependency resolution. If Inno Setup lives somewhere else, pass `-IsccPath 'C:\path\to\ISCC.exe'`.

The installer works per user, needs no administrator rights and includes an uninstaller.

## Your first call

1. Install VoiceNest on every PC and open it from the Start menu.
2. Click the sliders icon next to your name to open **Ajustes de audio** (audio settings). Set your name, microphone, output and buffer. The first time, VoiceNest gives you a bird's name; after that it remembers the one you used. The defaults use the Windows default devices.
3. On one PC, click **Crear sala** (create room).
4. On the others, the room appears in the sidebar under **En tu red** (on your network). Click its name to join. The refresh icon searches again.
5. Talk. A ring lights up around whoever is speaking.

<p align="center">
  <img src="docs/settings.png" width="620" alt="Audio settings: name, microphone, output and playback buffer">
</p>

**A private room.** When you create a room you can fill in **Clave (opcional)** (key). Rooms with a key show a padlock in the sidebar, and whoever clicks one is asked for the key before getting in. The key itself never travels over the network; see [Limits](#limits) for what it does and does not protect.

**Rooms you come back to.** Inside a room you joined, click the star at the top right. The room then appears under **Guardadas** (saved) in the sidebar, and one click joins it even when the search does not find it. Saved rooms are remembered by the host's IP address, so if the host's PC gets a different address from the router, save it again. Hover a saved room and click the cross to forget it.

**Your photo.** Click your own avatar at the bottom left and choose **Elegir foto…**. PNG, JPG, BMP, GIF and WebP work. The picture is cropped to a square and shrunk to 64 pixels, then sent to everyone in the room. **Quitar foto** goes back to your initial.

**If the room does not appear:** the host sees their IP address at the top right of the room. Click it to copy it, then use **Unirse por IP** (join by IP) on the other PC.

**Controls in a room**

| Control | What it does |
| --- | --- |
| Microphone button, or Ctrl+M | Stops sending your voice |
| Exit button | Leaves the room. If you are the host, it closes the room for everyone |
| Click someone's avatar | Sets how loud you hear that person, from silent to 200%. Only affects your PC |
| Click someone's avatar, then **Expulsar de la sala** | Host only. Removes that person. Their PC cannot rejoin until the host opens the room again |
| Star, top right | Guests only. Saves the room in the sidebar, or forgets it |
| Text box, then Enter | Sends a chat message to the room |
| Minimise | Moves VoiceNest to the system tray. Click the tray icon to bring it back; right-click for **Abrir VoiceNest** (open) and **Salir** (quit) |

To change device or buffer, leave the room and join again.

## Troubleshooting

- **The message card does not show over a game.** Games in exclusive fullscreen cover every other window. Switch the game to borderless or windowed mode.
- **Windows Firewall asks for permission.** Allow VoiceNest on **private** networks. The host listens on **UDP 51084**; guests use a temporary local port.
- **The room never shows up, even by IP.** Guest Wi-Fi networks often isolate clients from each other, which blocks direct connections. Use the main network.
- **Nobody hears you.** Check that Windows allows desktop apps to use the microphone, under Privacy settings.
- **Voices sound robotic or crackle.** Frames are arriving later than the buffer allows. VoiceNest lengthens the buffer by itself after the first late frames; hover over the buffer figure in the room to see how much it added. If it keeps happening on Wi-Fi, start from **Wi-Fi · 20 ms**.

## How it works

### Audio path and latency

- CPAL opens the microphone and the output through WASAPI. VoiceNest uses each device's default format, mixes input channels down to mono and resamples to 48 kHz. It asks for a 5 ms period when the device reports a compatible range, and falls back to the default buffer otherwise.
- Each voice datagram carries 240 samples of 16-bit PCM, a sequence number and the speaker's seat. That is 5 ms of audio and about 0.77 Mbit/s of PCM per stream. The host relays each voice to the other participants.
- The receiver reorders each stream separately and mixes the voices for playback. The buffer you pick is a starting point: when a frame misses its turn, the mixer waits one turn for it, and if frames keep arriving late it grows the buffer in 5 ms steps. After 15 quiet seconds it gives a step back. A lost frame is covered by the previous one, fading out, instead of a hard cut, and a sender whose sound card runs slightly fast is trimmed one frame at a time. The default **Ethernet** profile reserves 10 ms for arrival jitter. **Mínimo** tries a single frame (5 ms) and has less margin for late packets. **Wi-Fi** reserves 20 ms. Queues are bounded and the audio thread never waits on the network.
- The top right of a room shows the round-trip time and the buffer in use, including what the mixer added. Hover over it for the rest:
  - **RTT**: round trip from the guest to the host.
  - **Bloques de audio**: milliseconds of samples in the last delivery from the microphone and to the output.
  - **Tramas ausentes**: playback intervals where a speaker's expected frame was missing.
  - **Descartes locales**: audio queue overflows and captures that arrived too late to send.

Microphone-to-headphone latency includes capture, packetising, network, buffer and output. To measure it, record a reference pulse and the receiving PC's output on two channels of one audio interface, and divide the sample offset by the recording rate. Compare at least 30 pulses per profile and report the median and the 95th percentile along with the devices used. This repository does not include physical measurements.

### Chat and history

Chat travels over the same UDP socket as voice and never touches a server. The host numbers the messages and relays them. Each guest repeats its message with every heartbeat until it sees it published, and asks for any numbers it is missing, so packet loss delays a message but neither loses nor duplicates it. A message can be up to 400 bytes.

The host keeps the last 200 messages and hands them to anyone who joins later. Each PC also saves what it has seen in `%APPDATA%\VoiceNest\historial`, one text file per room name. Whoever opens a room with that name again opens it with its history. Delete the file to forget it.

### Key, kick and photos

A room with a key answers a join request with a random challenge tied to that guest's address. The guest replies with a SHA-256 of the challenge and the key, and the host compares. A reply overheard on the network cannot be reused from another machine. Kicking sends the guest a notice and blocks its IP address until the room is closed.

A profile photo is 64 × 64 RGB pixels, about 12 KB, sent in 26 small datagrams. The host announces which photo each seat has; each PC asks for the pieces it is missing until the picture is complete and matches its fingerprint. Your photo is kept in `%APPDATA%\VoiceNest\foto.rgb` and saved rooms in `salas.txt` next to it.

Older versions can still join rooms without a key; they just do not see photos.

### Interface

The interface is built with egui. The window has no Windows frame: VoiceNest draws its own title bar, so you drag it from the top strip or from the logo, and resize it from the edges. The emblem and the opening animation are drawn as vectors on every frame in `src/ui/bird.rs`, so there are no images to decode, and the Windows icon is a capture of that same drawing. Outside a room the window only repaints when something happens.

## Tests

```powershell
cargo test
```

The tests cover protocol validation, rooms with a key, kicking, profile photos reaching every participant, mixing with out-of-order sequences and counter wrap-around, per-person volume, reading and writing chat history, a chat test where a latecomer receives the history, and a UDP test with a host and two guests on loopback. That last one checks relaying, no echo back to the sender, muting, round-trip time, a participant leaving and the room closing. The network code runs on any platform, so the tests do too.

Physical audio has to be checked by hand, on two PCs with microphones and headphones.

## Limits

- VoiceNest uses its own protocol. Everyone in the call needs VoiceNest.
- Voice and chat are **not encrypted**. A room key decides who can join; it does not hide the conversation from someone capturing traffic on the same network, and such a person could also try to guess a short key offline. Without a key, a room is open to any machine that can reach the host. Use VoiceNest on a local network you trust.
- Kicking blocks an IP address, not a person: someone who changes PC or address can come back, so use a key as well if that matters.
- Windows only. Device and buffer choices last until you close the app; your name is remembered.
- No file sharing yet.

## Credits

The idea of talking inside one LAN was inspired by [LanVoice by jab0c](https://github.com/jab0c/LanVoice). The Rust code, the protocol, the interface and the icon were written for this project.
