# 桌面窗口

产品窗口是 Tauri 2。机器路径都在仓库根目录的 `.env`。

```powershell
pwsh scripts/dev.ps1
```

`scripts/dev.ps1` 读取 `.env`，把 `MINGW_BIN` 和 `NODE_BIN` 加进 `PATH`，再用 `RUSTUP_TOOLCHAIN` 在 `apps/canvas` 执行 `npm run tauri dev`。

打开的项目路径是 `.env` 里的 `ASTAHRUST_PROJECT`。
