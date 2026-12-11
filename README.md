**English** | [简体中文](./docs/README.zh-CN.md)

# Brown Dust 2 Mod Manager

[![GitHub License](https://img.shields.io/github/license/bruhnn/BD2ModManager)](https://github.com/bruhnn/BD2ModManager/blob/main/LICENSE)
[![GitHub Release](https://img.shields.io/github/v/release/bruhnn/BD2ModManager)](https://github.com/bruhnn/BD2ModManager/releases)
[![Total Downloads](https://img.shields.io/endpoint?url=https://shy-waterfall-2797.bruhnn.workers.dev/downloads)](https://github.com/bruhnn/BD2ModManager/releases)


> 🛠 Easily manage, preview, and sync mods for Brown Dust 2.
> 
> 🎉 **Download the latest version:** [GitHub Releases](https://github.com/bruhnn/BD2ModManager/releases)
>

If you have suggestions or run into any problems with the app, feel free to open an issue or contact me. See [Contributing](#-contributing).

> [!WARNING]
> **Before Uninstalling Brown Dust II !!!**
>
> If you use the **Symlink** sync method, unsync all mods before uninstalling the game. Otherwise, the game uninstaller may delete your mods from the staging folder.

## ❤️ Support the Project

If you enjoy the mod manager and want to support development, you can support me here:

<a href='https://ko-fi.com/N4N71GYS1Z' target='_blank'><img height='36' style='border:0px;height:36px;' src='https://storage.ko-fi.com/cdn/kofi1.png?v=6' border='0' alt='Buy Me a Coffee at ko-fi.com' /></a>
<a href='https://afdian.com/a/bruhnn' target='_blank'><img height='36' style='border:0px;height:36px;' src='https://pic1.afdiancdn.com/static/img/welcome/button-sponsorme.png' border='0' alt='在爱发电支持我' /></a>

---

## 🛠️ How to Use
1. **Download** the app from [GitHub Releases](https://github.com/bruhnn/BD2ModManager/releases).
2. **Select your Brown Dust 2 directory** (where `BrownDust II.exe` is located)
   - Example: F:\Neowiz\Browndust2\Browndust2_10000001
3. **Install BepInEx and BrownDustX**
   - Download both from the BrownDustX Discord:
     [discord.gg/B3Aqz6tDG2](https://discord.gg/B3Aqz6tDG2)

   - Manual Steps:
        
      **Install BepInEx**
      
      Extract the contents of the BepInEx archive into the **game folder** (you can open the game folder from the mod manager)
      (**NOT** the launcher folder).
     
      Your folder should look like this:
      ```text
         Browndust2_10000001/
         ├─ BepInEx/
         ├─ winhttp.dll
         └─ BrownDust II.exe
      ```
  
      > The BepInEx archive from the BrownDustX Discord already includes ConfigurationManager.
   
      **Install BrownDustX**
     
      Extract the `BepInEx` folder from `BrownDustX-[VERSION].zip`
      into the same game folder.
     
      Your folder should look like this:
      ```text
         Browndust2_10000001/
         ├─ BepInEx/
         │  └─ plugins/
         │     └─ BrownDustX/
         └─ BrownDust II.exe
      ```
4. **Verify the installation**
   - Launch the game.
   - On the loading screen, the game version and BrownDustX version should appear in red at the top-right corner.
5. **Add your mods** by:
   - Moving them into the `mods/` folder  
     ⚠️ **Note:** This is *not* the BrownDustX `mods` directory. It's a separate folder used by this manager
6. **Enable or disable mods**.
7. **Sync your mods** to apply changes:
   - This will create a folder named `BD2MM` inside the `BrownDustX` mods folder with all your enabled mods.

> ⚠️ After making any changes (enable, disable, delete, rename), you **must sync** your mods to update the game folder.

### Sync Method: Copy vs Symlink

Choose how mods are synced to your BrownDust X `mods` folder:

#### 📁 Copy
Copies all enabled mods into the folder.  

- ✅ No admin rights needed
- ❌ Slower
- ❌ Uses more disk space

#### 🔗 Symlink  
Creates shortcuts instead of copying files.  

- ✅ Much faster
- ✅ Saves disk space
- ❌ Requires admin rights

#### Example Comparison (383 mods)

| Copy | Symlink |
|------|---------|
| <img src="./docs/screenshots/sync_copy_v405.gif" width="260" /> | <img src="./docs/screenshots/sync_symlink_v405.gif" width="260" /> |

---

## 🐧 Linux (Wine / Proton)

Download the `-Linux.AppImage` from [GitHub Releases](https://github.com/bruhnn/BD2ModManager/releases). The game runs through Wine or Proton; the mod manager handles that for you in **Settings › Wine / Proton**.

- **Auto** (default): the game is started through the launcher that installed it: Lutris, Heroic, Bottles, Faugus or a Steam non-Steam shortcut. If none is found, the system `wine` is used in the prefix that contains the game folder.
- **Manual**: choose the runner yourself.
  - **Wine**: a `wine` binary, a Wine build folder (e.g. a Lutris `wine-ge` runner) or a command in `PATH`. The prefix defaults to `~/.wine`.
  - **Proton**: a Proton folder (Steam, GE-Proton...). With **umu-launcher** turned on (recommended), the game is started with `umu-run`, which sets up the Steam Runtime like Steam does. Without it, the `proton run` script is used directly. The prefix is the `compatdata` folder (or its `pfx` folder).
  - A **wrapper** command (`gamemoderun`, `mangohud`...) and extra **environment variables** can be added. The settings show the exact command that will run.
  - **Launch without mods** works in this mode: BepInEx is turned off with `WINEDLLOVERRIDES=winhttp=b`.

BepInEx needs the `winhttp` DLL override: the mod manager adds it to the prefix and to `WINEDLLOVERRIDES` when it launches the game. If you launch from another launcher, add `WINEDLLOVERRIDES="winhttp=n,b"` there.

In manual mode the game's output is written to `game.log` in the logs folder.

## 📸 Screenshots

### Mods Page (v4.5.0)
![Mods Page](./docs/screenshots/mods_page_v450.png)

### Characters Page (v4.5.0)

| Characters grid | Olivier · Magical Winter |
| --- | --- |
| [![Characters grid with costume cards and filters](./docs/screenshots/characters_page_v450.png)](./docs/screenshots/characters_page_v450.png) | [![Olivier's character page with her costumes and censored frames from HCoel's cutscene mods](./docs/screenshots/character_details_v450.png)](./docs/screenshots/character_details_v450.png) |

### Built-in Mod Preview (v4.5.0)
![The Mod Preview panel docked beside the Mods page, showing Luvencia's Override Santa cutscene](./docs/screenshots/mod_preview_embedded_v450.png)

---

## 🧰 Community & Related Projects

- [**Brown Dust 2 Modding (by kxdekxde)**](https://browndust2modding.pages.dev/) – Tools, guides, and resources for modding Brown Dust 2
- [**Brown Dust 2 Mod Manager (by kxdekxde)**](https://browndust2modding.pages.dev/browndust2modmanager) – An alternative mod manager for Brown Dust 2

## ❓ FAQ

### Where can I get mods?
You can find mods on the BrownDustX Discord server: [https://discord.gg/B3Aqz6tDG2](https://discord.gg/B3Aqz6tDG2)

## 💡 Contributing

Bug reports, suggestions, and pull requests are welcome!

- [Reporting issues](./CONTRIBUTING.md#reporting-issues)
- [Contributing with code](./CONTRIBUTING.md#contributing-code)

## 🤝 Credits & Thanks

- Character assets by [myssal/Brown-Dust-2-Asset](https://github.com/myssal/Brown-Dust-2-Asset)
- Thanks to **Synae** for *BrownDustX*
- Thanks to everyone who contributed by reporting bugs and suggesting features.

## 📄 License

BD2ModManager is licensed under [GPL-3.0](./LICENSE). See [NOTICE](./NOTICE) for the attribution requirements that apply to copies and modified versions.

## ✨ Star History

<a href="https://www.star-history.com/?repos=bruhnn%2Fbd2modmanager&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=bruhnn/bd2modmanager&type=date&theme=dark&legend=top-left&sealed_token=VQzqGVDS8aADxliuGNidMHsOzgTt1UN6wielhchPghaRGoXLtIgp5QZVGbMvw2tQ4YaeKFQO7Jqs0gOIFhGoladBRnTqNSQbPrUnfZ8v2HtYHP_vHRZIkNA_zi3ya__awL_ybKHxWvTleXDD5UoC4QhfI0cdfol4BKEppmMlqM6TUCqgec9qcjzkYiZw" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=bruhnn/bd2modmanager&type=date&legend=top-left&sealed_token=VQzqGVDS8aADxliuGNidMHsOzgTt1UN6wielhchPghaRGoXLtIgp5QZVGbMvw2tQ4YaeKFQO7Jqs0gOIFhGoladBRnTqNSQbPrUnfZ8v2HtYHP_vHRZIkNA_zi3ya__awL_ybKHxWvTleXDD5UoC4QhfI0cdfol4BKEppmMlqM6TUCqgec9qcjzkYiZw" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=bruhnn/bd2modmanager&type=date&legend=top-left&sealed_token=VQzqGVDS8aADxliuGNidMHsOzgTt1UN6wielhchPghaRGoXLtIgp5QZVGbMvw2tQ4YaeKFQO7Jqs0gOIFhGoladBRnTqNSQbPrUnfZ8v2HtYHP_vHRZIkNA_zi3ya__awL_ybKHxWvTleXDD5UoC4QhfI0cdfol4BKEppmMlqM6TUCqgec9qcjzkYiZw" />
 </picture>
</a>
