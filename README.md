# wow-addons

Installs and updates World of Warcraft addons from CurseForge and GitHub releases, without a mod manager app.

The manifest (`~/.config/wow-addons/addons.toml`, or `$WOW_ADDONS_CONFIG`) names the AddOns folder, the game version to match and each addon's source:

```toml
addons_dir = "~/Games/battlenet/drive_c/Program Files (x86)/World of Warcraft/_forever_/Interface/AddOns"
game_version = "1.60"

[addons.blizzmove]
curseforge = 17809

[addons.spoken]
github = "rusty-key/spoken-wow"
tag_prefix = "spoken/v"
```

| Command | Does |
|---|---|
| `wow-addons` | installed vs newest for each addon, and AddOns folders nothing manages |
| `wow-addons update [names...]` | installs missing addons and updates outdated ones |
| `wow-addons add <name> --curseforge <id>` | adds a CurseForge addon and installs it |
| `wow-addons add <name> --github <owner/repo> --tag-prefix <prefix>` | adds a GitHub-release addon and installs it |
| `wow-addons remove <name>` | deletes its folders and drops it from the manifest |
| `wow-addons adopt <name> <file id or tag> <folders...>` | records an addon already installed, without downloading |

A CurseForge addon resolves to the newest file tagged with the game version (`1.60` matches `1.60.x`). A GitHub addon resolves to the newest stable release whose tag starts with the prefix and has a `.zip` asset.

What is installed lives in `Interface/wow-addons-state.json` beside the AddOns folder; downloads unpack in `Interface/.wow-addons/` and move into AddOns, replacing the addon's old folders.

Build: `cargo build --release`, then copy `target/release/wow-addons` onto your PATH.
