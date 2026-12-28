# MHGURecomp Quest Calm

**任务完成后不被打扰** —— 适用于 MHGURecomp 的 Forge 2.0 插件，让怪物在任务成功结算后的 60 秒窗口里不再锁定猎人或随从猫，方便挖素材、采集。

Forge 插件显示名：`MHGURecomp Quest Calm`；mod 文件夹：`MHGURecomp-Quest-Calm`。

[下载安装包](https://github.com/XDfield/MHGURecomp-Quest-Calm/releases/download/v0.1.0/MHGURecomp-Quest-Calm_v0.1.0.zip) · [Release v0.1.0](https://github.com/XDfield/MHGURecomp-Quest-Calm/releases/tag/v0.1.0)

## 功能

- 任务成功通关后，怪物不再把猎人或 AI 随从猫选为目标。
- 只修改**最终目标选择/提交**：不修改伤害、血量、体力、道具、存档或任务奖励。
- 任务进行中、任务失败、据点等非任务场景完全不影响，怪物照常行动。
- 无配置文件，装上即用，不依赖额外 UI。

## 生效条件

只有同时满足以下条件才生效：

- `quest.phase == 3`：任务已通关
- `quest.subphase < 8`：处于正常结算阶段
- `quest.result == 0` 或 `3`：任务成功

## 原理

本插件只在最终目标选择路径上做过滤：

| 入口 | 作用 |
|---|---|
| `select` (`main+0xC5B14`) | 原生选中猎人(1)或 AI 随从猫(2)后，把请求改写为无目标(255) |
| `target` (`main+0xC6E14`) | 提交目标后检查状态槽 0/1；若仍指向猎人/猫，则用 255 重新提交作为兜底 |

仇恨加值与仇恨更新（`0xBB7A0` / `0xBBF98`）保持原版逻辑：它们只维护四个仇恨数值，所有目标解析最终都经过 `select`，所以不需要额外拦截。这样少两个 hook，也不会和挂 `0xBBF98` 的其他插件（例如 High Frame Rate Fixes）争用入口。

明确不修改的内容：

- 怪物已经出手的攻击、固定轨迹攻击、范围伤害和碰撞仍然存在，可能擦到猎人。
- 不会强制怪物离开或让怪物变木桩，只阻止它把猎人/随从猫选为目标。
- 不改动任务奖励、怪物血量、伤害计算或玩家存档。

## 安装

1. 关闭游戏。
2. 解压 `MHGURecomp-Quest-Calm_v0.1.0.zip`，把其中的 `MHGURecomp-Quest-Calm` 文件夹放到 MHGURecomp 的 `mods` 目录下：

```text
mods/MHGURecomp-Quest-Calm/romfs/nativeNX/plugins/mhgu_quest_calm.nro
```

3. 在 `mods/load_order.txt` 末尾加入（或通过游戏内 MOD 菜单启用）：

```text
MHGURecomp-Quest-Calm
```

4. 重启游戏。

Recomp 自带 Forge，无需额外前置。mods 只在游戏启动时读取，装好后必须完全退出并重启游戏。

### 卸载

关闭游戏后删除 `mods/MHGURecomp-Quest-Calm` 文件夹，并从 `mods/load_order.txt` 中移除 `MHGURecomp-Quest-Calm`。

### 与 PALICO_NO_AGGRO 共存

`PALICO_NO_AGGRO` 也使用 `select/target` 两个入口；Forge 的入口 hook 是链式的，两个插件可以共存。`MHGURecomp Quest Calm` 放在 `load_order.txt` 更靠后的位置时会位于链的最上层。

## 日志

启动后查看日志：

```sh
tr -d '\000' < <游戏目录>/log.txt | grep -a '\[questcalm\]'
```

正常启动应看到：

```text
[questcalm] select at +0xc5b14: chained
[questcalm] target at +0xc6e14: chained
[questcalm] base=0x00200000 hooks select=1 target=1
```

任务成功结算后应看到：

```text
[questcalm] quest clear detected: q=0x... phase=3 result=0/3 sub=...
[questcalm] clear active: hits select=... target=...
[questcalm] clear window ended (hits select=... target=...)
```

- `select=` 增长说明目标选择已被拦截。
- `target=` 可能长期为 `0`，因为 `select` 已经把请求改为 255，`target` 只作为绕过 select 的兜底路径。
- 如果日志中 `select/target` 显示为 `unknown entry`，说明当前游戏版本不是 MHGU 1.4.0，或入口已被其他工具修改；插件不会安装不匹配的 hook。

## 验证范围

- 已验证 MHGU 1.4.0 / Recomp Forge 2.0：任务成功结算后，`select` 命中增长，怪物不再把猎人或 AI 随从猫选为目标。
- 未逐一覆盖所有任务类型、特殊攻击、联机各种组合和所有 Recomp 版本。
- 偏移绑定 MHGU 1.4.0，游戏版本不同或入口特征不符时会跳过安装。

当前发布 NRO SHA-256：`c5f94d92df4fb83cfd3305be48591f33eecfdf417f3c52ea65974f0645d28ed4`

## 从源码构建

需要：

- Rust nightly + `rust-src`
- `cargo-mhgu-forge` 2.0.0（`cargo-forge`）
- ARM GNU Toolchain（`arm-none-eabi-gcc` / `arm-none-eabi-ld`）

在当前目录执行：

```sh
./build.sh
```

产物为 `mhgu_quest_calm.nro`。`build.sh` 默认使用仓库内的 `tools/armeabi-ld.sh` 调用 `arm-none-eabi-ld`；如果使用完整工具链，也可以自行设置 `CARGO_TARGET_ARMV7A_NONE_EABI_LINKER`。

打包 Release zip：

```sh
cp mhgu_quest_calm.nro release/mhgu_quest_calm.nro
python3 tools/package.py
```

## 许可

MIT License，详见 [LICENSE](LICENSE)。
