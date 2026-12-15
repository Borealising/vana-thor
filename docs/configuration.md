# Playing and configuration

## Play

```sh
target/release/vana-client
```

Started without a subcommand (or with `play`), the client opens on the game's login screen. Its Server Type picks
Private, an LSB server whose address and account you type there (the ports come from the config file), or PlayOnline,
which signs in with a PlayOnline ID and a Square Enix account in place of the PlayOnline Viewer.

On Linux the client installs itself the first time it starts: it copies itself to
`~/.local/share/vana-client/vana-client` and adds an application menu entry and its icon that start that copy.
In-app updates replace the copy you run. Wayland compositors find the window's icon through this entry.

To create an account on the server from the command line:

```sh
target/release/vana-client account-create --credentials account.json --user NAME
```

This writes the username and a generated password to `account.json`.

## Configuration

Settings are in `config.json` in the config folder: `~/.config/vana-client` on Linux, `%APPDATA%\vana-client` on
Windows and `~/Library/Application Support/vana-client` on macOS. The client's data (the game files by default,
mods, `known_servers.json` and the log, `vana-client.log`, with the run before it as `vana-client.prev.log`) is in the
data folder: `~/.local/share/vana-client` on Linux, and the same folder as the config on Windows and macOS. The file
is created on first save, and most options can be changed from the in-game Config menus. The fields you may need to set by hand:

| Field | Default | Meaning |
|---|---|---|
| `server` | `127.0.0.1` | LSB server address |
| `auth_port`, `data_port`, `view_port` | `54231`, `54230`, `54001` | LSB login and lobby ports |
| `profile_port`, `irc_port` | `51220`, `51240` | The server's Friend List ports |
| `game_dir` | `game` in the data folder (`/storage/emulated/0/Game/FFXI` on Android) | Folder that holds `FINAL FANTASY XI` |
| `server_game_dirs` | empty | A game folder per server, for a server whose text ids follow another copy of the game files (the login form's Account window, Game files) |
| `client_version` | `30261006_0` | Version sent to the lobby; must be at least the server's `CLIENT_VER`. A patch applied to the game files (`vana-client update`) moves it up |
| `frame_limit` | `300` (`60` on Android) | Frame limit in fps, `0` for unlimited |
| `gpu` | empty | Graphics adapter by name; empty picks the high-performance one (the `WGPU_BACKEND` environment variable, e.g. `vulkan` or `gl`, picks the graphics API) |
| `audio_device` | empty | Output device; empty uses the system default |
| `gamepad`, `gamepad_padsin` ... | | See [Gamepad](gamepad.md) |
