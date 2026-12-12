[English](../README.md) | **简体中文**

# Brown Dust 2 Mod Manager

[![GitHub License](https://img.shields.io/github/license/bruhnn/BD2ModManager)](https://github.com/bruhnn/BD2ModManager/blob/main/LICENSE)
[![GitHub Release](https://img.shields.io/github/v/release/bruhnn/BD2ModManager)](https://github.com/bruhnn/BD2ModManager/releases)
[![Total Downloads](https://img.shields.io/endpoint?url=https://shy-waterfall-2797.bruhnn.workers.dev/downloads)](https://github.com/bruhnn/BD2ModManager/releases)


> 🛠 轻松管理、预览和同步 Brown Dust 2 的模组。
> 
> 🎉 **下载最新版本：** [GitHub Releases](https://github.com/bruhnn/BD2ModManager/releases)
>

如果你有任何建议或在使用中遇到问题，欢迎提交 issue 或联系我。请参阅 [参与贡献](#-参与贡献)。

> [!WARNING]
> **卸载 Brown Dust II 之前！！！**
>
> 如果你使用 **符号链接（Symlink）** 同步方式，请在卸载游戏前取消同步所有模组。否则，游戏卸载程序可能会删除暂存文件夹中的模组。

## ❤️ 支持项目

如果你喜欢这个模组管理器并希望支持开发，可以通过以下方式支持我：

<a href='https://afdian.com/a/bruhnn' target='_blank'><img height='36' style='border:0px;height:36px;' src='https://pic1.afdiancdn.com/static/img/welcome/button-sponsorme.png' border='0' alt='在爱发电支持我' /></a>
<a href='https://ko-fi.com/N4N71GYS1Z' target='_blank'><img height='36' style='border:0px;height:36px;' src='https://storage.ko-fi.com/cdn/kofi1.png?v=6' border='0' alt='Buy Me a Coffee at ko-fi.com' /></a>

---

## 🛠️ 使用方法
1. 从 [GitHub Releases](https://github.com/bruhnn/BD2ModManager/releases) **下载** 本软件。
2. **选择 Brown Dust 2 游戏目录**（`BrownDust II.exe` 所在的文件夹）
   - 例如：F:\Neowiz\Browndust2\Browndust2_10000001
3. **安装 BepInEx 和 BrownDustX**
   - 两者都可以在 BrownDustX Discord 下载：
     [discord.gg/B3Aqz6tDG2](https://discord.gg/B3Aqz6tDG2)

   - 手动安装步骤：
        
      **安装 BepInEx**
      
      将 BepInEx 压缩包的内容解压到 **游戏文件夹**（可以在模组管理器中打开游戏文件夹）
      （**不是** 启动器文件夹）。
     
      你的文件夹应如下所示：
      ```text
         Browndust2_10000001/
         ├─ BepInEx/
         ├─ winhttp.dll
         └─ BrownDust II.exe
      ```
  
      > BrownDustX Discord 提供的 BepInEx 压缩包已包含 ConfigurationManager。
   
      **安装 BrownDustX**
     
      将 `BrownDustX-[版本].zip` 中的 `BepInEx` 文件夹
      解压到同一个游戏文件夹。
     
      你的文件夹应如下所示：
      ```text
         Browndust2_10000001/
         ├─ BepInEx/
         │  └─ plugins/
         │     └─ BrownDustX/
         └─ BrownDust II.exe
      ```
4. **检查是否安装成功**
   - 启动游戏。
   - 在加载界面的右上角，应以红色显示游戏版本和 BrownDustX 版本。
5. **添加模组**：
   - 将模组移动到 `mods/` 文件夹  
     ⚠️ **注意：** 这 *不是* BrownDustX 的 `mods` 文件夹，而是本管理器单独使用的文件夹
6. **启用或禁用模组**。
7. **同步模组** 以应用更改：
   - 这会在 `BrownDustX` 的 mods 文件夹中创建名为 `BD2MM` 的文件夹，包含所有已启用的模组。

> ⚠️ 每次更改（启用、禁用、删除、重命名）后，都 **必须同步** 模组才能更新游戏文件夹。

### 同步方式：复制 vs 符号链接

选择如何将模组同步到 BrownDust X 的 `mods` 文件夹：

#### 📁 复制（Copy）
将所有已启用的模组复制到该文件夹。  

- ✅ 不需要管理员权限
- ❌ 较慢
- ❌ 占用更多磁盘空间

#### 🔗 符号链接（Symlink）  
创建快捷方式，而不是复制文件。  

- ✅ 速度快得多
- ✅ 节省磁盘空间
- ❌ 需要管理员权限

#### 对比示例（383 个模组）

| 复制 | 符号链接 |
|------|---------|
| <img src="./screenshots/sync_copy_v405.gif" width="260" /> | <img src="./screenshots/sync_symlink_v405.gif" width="260" /> |

---

## 📸 截图

### 模组页面 (v4.5.0)
![模组页面](./screenshots/mods_page_v450.png)

### 角色页面 (v4.5.0)

| 角色网格 | 奥利维耶 · 魔法冬日 |
| --- | --- |
| [![带有服装卡片和筛选器的角色网格](./screenshots/characters_page_v450.png)](./screenshots/characters_page_v450.png) | [![奥利维耶的角色详情页，展示服装与 HCoel 技能动画模组的遮挡处理画面](./screenshots/character_details_v450.png)](./screenshots/character_details_v450.png) |

### 内置模组预览 (v4.5.0)
![停靠在模组页面旁的预览面板，展示卢班希亚的逾矩圣诞技能动画](./screenshots/mod_preview_embedded_v450.png)

---

## 🧰 社区与相关项目

- [**Brown Dust 2 Modding（作者 kxdekxde）**](https://browndust2modding.pages.dev/) – Brown Dust 2 模组制作的工具、教程和资源
- [**Brown Dust 2 Mod Manager（作者 kxdekxde）**](https://browndust2modding.pages.dev/browndust2modmanager) – 另一款 Brown Dust 2 模组管理器

## ❓ 常见问题

### 在哪里可以获取模组？
可以在 BrownDustX Discord 服务器获取模组：[https://discord.gg/B3Aqz6tDG2](https://discord.gg/B3Aqz6tDG2)

## 💡 参与贡献

欢迎报告错误、提出建议和提交 Pull Request！

- [报告问题](../CONTRIBUTING.md#reporting-issues)
- [贡献代码](../CONTRIBUTING.md#contributing-code)

## 🤝 致谢

- 角色素材来自 [myssal/Brown-Dust-2-Asset](https://github.com/myssal/Brown-Dust-2-Asset)
- 感谢 **Synae** 制作 *BrownDustX*
- 感谢所有报告错误和提出建议的用户。

## 📄 许可证

BD2ModManager 采用 [GPL-3.0](../LICENSE) 许可证。复制或修改本程序时需遵守的署名要求请参阅 [NOTICE](../NOTICE)。
