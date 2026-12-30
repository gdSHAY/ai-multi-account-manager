# AI 多账号管工具（RYB-Switch）

<p align="center">
  <img src="src/assets/icons/ryb-switch-icon.svg" alt="RYB-Switch Logo" width="96" />
</p>

<p align="center">
  一款面向多平台 AI IDE / CLI / 桌面端的本地<strong>多账号切换、配额监控、应用多开与扩展管理</strong>工具<br />
  基于 <a href="https://github.com/jlcodes99/cockpit-tools">Cockpit Tools v1.7.2</a> 定制修改 · <strong>新增 Muse 多账号切换</strong> · <strong>iOS 26 液态毛玻璃 UI</strong> · <strong>零推广 / 零中转站</strong> · <strong>Windows 免安装便携版</strong>
</p>

---

## 界面预览

| 仪表盘（iOS 26 毛玻璃 + Glisse 按钮） | Antigravity 卡片（默认完整刷新时间） | Muse 多账号与独立代理（Windows） | 应用设置（v1.7.2） |
| :---: | :---: | :---: | :---: |
| ![RYB-Switch 仪表盘](docs/images/ryb-switch-dashboard.png) | ![RYB-Switch Antigravity 卡片](docs/images/ryb-switch-antigravity.png) | ![RYB-Switch Muse 多账号切换](docs/images/ryb-switch-muse.png) | ![RYB-Switch 应用设置](docs/images/ryb-switch-settings.png) |

---

## 相比原版的定制与改进

- **彻底移除推广与中转站**：删除顶部推广横幅（`TopCenterPromoBanner`）、远程广告拉取逻辑以及内置中转站（`api-relay` / `APIKEY.FUN` / `APIKEY.FAN`）入口与模块，启动更纯净。
- **保留通用自定义 API 能力**：不影响用户自己在 Codex 等平台填写的官方或第三方 OpenAI / Anthropic 兼容 API Key 与模型供应商。
- **全新品牌与图标**：统一重命名为 **RYB-Switch**，重新设计 iOS Squircle 连续圆角玻璃质感图标并重新生成全套图标资源。
- **iOS 26 + Glisse 液态毛玻璃界面**：引入 [Glisse](https://github.com/0kzh/glisse) 液态玻璃组件库与 iOS 26 光感渐变背景，所有按钮、卡片、侧边栏、分段标签和开关统一为毛玻璃拟态风格，支持浅色 / 深色双主题。
- **禁用上游自动更新**：移除上游 Cockpit Tools 自动更新检测与安装入口，防止被原版覆盖。
- **修复启动卡 90% 死循环**：修复 `GlisseButtonEnhancer` 中 `MutationObserver` 同步修改类名导致的微任务死循环，并移除全屏背景 `data-glisse-backdrop` 属性以显著降低空闲 GPU 占用，改用 Chromium/WebView2 原生逐按钮 `backdrop-filter` 折射。
- **Windows 免安装便携版**：打包为单目录免安装版 `.exe`（压缩包约 55.6 MB），**静态链接 VC++ 运行库（`+crt-static`）**，无需额外安装 Visual C++ Redistributable，解压即用，兼容现有 `.cockpit_tools` 本地账号数据目录。
- **Antigravity 卡片时间显示优化（v1.7.2）**：
  - 默认时间显示模式从「切换时间」改为优先显示 **「刷新时间」**（下拉菜单与设置页外观选项同步优先，仍可随时切换为切换时间）。
  - 将时间控件从顶部「加备注 / 代理」拥挤行下移至底部 **「可用 AI 积分」同行右侧**，完整显示日期与时间（如 `刷新时间：2026/12/30 19:50`），彻底解决省略号截断问题。
- **Windows `.lnk` 快捷方式版本识别修复**：支持解析指向 `wscript.exe` / 代理启动脚本的 Antigravity `.lnk` 快捷方式，自动从 `WorkingDirectory` 定位真实 `Antigravity.exe` 目录并读取版本，解决切号报错「无法确认客户端版本，请检查安装路径后重试」。
- **同步上游 Cockpit Tools v1.6.4 ~ v1.7.2 核心更新与修复**：
  - **双界面布局（v1.7.0 ~ v1.7.2）**：新增现代「工作台」与「经典版」双布局，可在「设置 → 外观」随时切换且保留全部账号与数据。
  - **SSH 远端环境切换**：侧边栏支持「本机环境 / SSH 远端环境」切换器，可直接管理远端 Codex、Claude Code 与 Antigravity 账号，多文件切号支持预校验与失败回滚；v1.7.2 优化缺失 `sh` 的 Windows 主机提示。
  - **Antigravity**：默认接入官方 `agy` CLI（统一授权、续期、配额、唤醒、就地重授权、可复制错误信息与申诉链接）；支持 **Gemini Helium** 与 **Orca** 隔离会话统计；支持可选「旧版授权（兼容模式）」与单账号可选 **Token 直查（风险）**；v1.7.2 支持 5 小时剩余额度按模型合计（可超过 100%）并精简历史用量缓存。
  - **Codex**：API 服务新增「ACP 会话」、账号置顶与标签筛选、SSH 项目可选原生 Tab 预测、AIGROW `GPT-6.3 Astra`、额度历史账号池总览、会话修复预览与恢复旧备份置顶记录、本地网关首响耗时显示；`cockpit-cli` 与 MCP 同步支持置顶、标签/分组管理及模型指纹测试。
  - **Claude / WorkBuddy Code CN / UI 与稳定性**：CodeBuddy CN 重命名为 **WorkBuddy Code CN**；Claude Code AIGROW 预设支持 Claude Sonnet 5.6 / Opus 5.6；Claude Desktop 显示订阅状态与续费/到期信息；修复 WorkBuddy AI 启动代理绕过；优化 Codex 账号与 API 页按需加载；Windows `--lib` 测试原生嵌入 Common-Controls v6 清单并静态链接 VC++ 运行库。
- **新增 Windows 商店版 Muse 多账号切换**（实现参考 [MRtianchao/MuseDock](https://github.com/MRtianchao/MuseDock)，MIT）：原生 Rust 集成，完整支持资料隔离切换、崩溃安全恢复、独立代理与出口 IP 检测。

---

## 支持的 AI 平台一览（20+）

| 类别 | 支持平台 |
| --- | --- |
| **主流 AI IDE / 桌面端** | Antigravity（App / IDE / `agy` CLI）、Claude（Desktop / CLI）、Codex、Cursor、Windsurf、Kiro、GitHub Copilot、Zed、ZCode、**Muse（Windows 商店版）** |
| **国内与新兴 IDE 套件** | CodeBuddy、CodeBuddy CN、Qoder、Qoder CN、Trae、TraeWork、Trae CN、TraeWork CN、WorkBuddy、WorkBuddy AI、MiniMax Code |
| **CLI 与聚合客户端** | Grok CLI、T3 Code、Orca、Gemini 桌面版（macOS） |

> 平台列表支持在「平台布局」中自由排序、分组或隐藏不常用的平台。

---

## 全部功能详解

### 1. 可视化仪表盘（Dashboard）
- **全局账号概览**：一屏聚合所有已启用平台的账号总数与各平台状态卡片。
- **实时配额监控**：直观展示各平台/模型的剩余配额、积分余额、订阅等级（Plan）与重置周期进度条。
- **快捷操作**：一键刷新全部/单个平台配额、一键切换「查看所有账号」、自定义平台布局与消息通知中心。
- **配额预测面板**：内置 **Antigravity 配额预测**，直观查看配额消耗与重置节奏。

### 2. 全平台账号管理与一键切号
- **多种导入方式**：支持 OAuth 浏览器授权、Refresh Token / Access Token 导入、JSON 批量导入导出、本机已登录客户端自动导入及插件同步。
- **真实切号注入**：按照各客户端真实凭据落盘格式（SQLite、JSON、加密凭据文件、系统凭据或环境变量）安全写回，并支持可选自动重启目标客户端。
- **批量整理**：支持账号标签（Tag）、备注、搜索、套餐筛选、回收站（安全移除与恢复）、批量刷新与批量删除。
- **Antigravity 专项能力**：
  - 统一启动弹框支持选择 Antigravity App、IDE 或官方 `agy` CLI（可指定工作目录）。
  - 支持 IDE 2.6+ 共享登录模式，也支持 **CLI 独立登录**（为每个账号隔离独立主目录、配置与历史，桌面端与多个 `agy` CLI 可并行使用不同账号）。
- **Claude 专项能力**：统一管理 Claude Desktop 与 Claude CLI 账号，支持第三方 Gateway 配置与剪贴板 JSON 导入。
- **Grok CLI 专项能力**：支持 xAI 官方 OIDC device flow OAuth 授权、官方 API Key 及 OpenAI 兼容第三方 `Base URL`，按账号专属 `config.toml` / `GROK_HOME` 注入。
- **CodeBuddy / CodeBuddy CN**：支持桌面版与官方 `codebuddy` CLI 启动，展示套餐与加量包/积分明细及模型限流探测。
- **ZCode / Zed / Qoder / Trae 套件 / WorkBuddy / MiniMax Code**：均支持对应客户端的本机导入、配额/积分查询、切号注入与批量管理。
- **T3 Code & Orca**：统一管理接入的提供方账号绑定、订阅与真实额度、工作区参数与本机配置导入。
- **Gemini 桌面版（macOS）**：支持账号授权、额度与 AI 点数查询、切号启动及备注 JSON 导入导出。

### 2.1 Muse 多账号切换与独立代理（Windows）
参考 [MRtianchao/MuseDock](https://github.com/MRtianchao/MuseDock)（MIT）并以原生 Rust 实现，专门适配 Microsoft Store 商店版 **Muse**（`Facebook.Muse_8xx8rvfyw5nnt`）：
- **崩溃安全两阶段切换与自动恢复**：切换账号前检测 Muse 及其辅助进程是否退出，通过带记录的两阶段 `LocalState` 资料目录原子交换（支持故障回滚与中断恢复提示）安全隔离各账号登录态与会话数据。
- **账号级独立 HTTP / SOCKS5 代理**：支持全局默认代理与单账号独立覆盖（跟随默认 / 系统 / HTTP / SOCKS5）；SOCKS5 凭据采用 **Windows 当前用户 DPAPI** 加密存储，启动时自动开启本机回环 HTTP→SOCKS5 转发桥，并随 Muse 退出自动释放。
- **出口 IP 与归属地检测**：内置代理探测，通过 `https://api.country.is/` 实时验证当前配置或单个账号的出口 IP、国家/地区码与延迟。
- **MSIX 桌面包代理注入与完整生命周期**：经由 `Invoke-CommandInDesktopPackage` 启动商店版 Muse 并注入 `HTTP_PROXY` / `HTTPS_PROXY` / `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`；支持一键切换并启动、重启应用代理、归档/恢复、已归档账号二次确认永久删除，以及系统托盘快捷入口。

### 3. 应用多开与多实例隔离（Instances）
支持 **Antigravity、Codex、Claude、GitHub Copilot（VS Code）、Windsurf、Kiro、Cursor、Grok CLI、CodeBuddy、CodeBuddy CN、Qoder、Trae、WorkBuddy、MiniMax Code、ZCode** 等多平台独立实例管理：
- **独立目录与配置隔离**：每个受管实例拥有独立的用户数据目录、会话目录、启动参数与工作目录。
- **账号绑定**：支持为不同实例绑定不同账号（或跟随当前默认账号），多项目多账号并行互不干扰。
- **生命周期管理**：一键启动、停止、聚焦窗口、强制关闭、批量关闭与终端命令生成。
- **Codex 批量续跑与运行中自动切号**：
  - 切号或重启时自动核对中断的前后台会话，按实例发送续跑提示词，避免重复发送已完成任务。
  - 可选开启「允许任务运行期间自动切号」，达到配额阈值且有可用账号时倒计时切换（可随时取消）。

### 4. Codex 本地原生 Rust API 服务
内置宿主级 Rust 原生网关引擎（无需 Go 工具链或外部 sidecar）：
- **多协议兼容**：支持 Responses（HTTP / SSE / WebSocket）、上下文压缩（`/responses/compact`），以及 Chat Completions、Claude、Gemini、Ollama 协议兼容。
- **ChatGPT 官方授权通道**：可在 API 服务管理成员中为已有 Codex 账号绑定 OpenAI Sign in with ChatGPT 授权，支持「官方优先 / 仅本地」策略，异常时安全回退。
- **自动能力兜底**：当前账号不支持请求所需能力时，自动在当前 Key 已授权账号池中匹配兼容账号。
- **自动续接上下文与请求身份对照**：本地 SQLite 缓存完整 Responses 检查点与密文归属（独立于正文快照开关），支持跨账号安全续接；请求详情可对照原始 `Session-Id` / `Thread-Id`、上游请求头与传输方式。
- **Claude 模型网关**：支持 Anthropic 协议（`x-api-key` 或 Bearer 鉴权），支持流式输出、工具调用、MCP 与网页搜索结果回放。
- **语音反代**：支持实时语音路由及 `/transcribe`、`/v1/audio/transcriptions`、`/v1/audio/translations`、`/v1/audio/speech`。
- **原生下一步预测（Tab）**：可为本地 API 接入开启 Tab 预测增强。
- **模型测智（Pelican）**：内置鹈鹕测智入口与历史记录管理。

### 5. 本地 Token 用量统计（Antigravity & 仪表盘）
- 统计近 30 天（及多维度）的 **输入 / 思考 / 输出 / 缓存 Token** 用量与缓存命中率。
- 提供会话级用量明细与配额消耗趋势参考，数据完全在本地读取与汇总。

### 6. 唤醒任务与账户检测（Wakeup & Verification）
- **定时唤醒任务**：支持配置定时任务自动唤醒指定 AI 模型，提前触发配额重置周期。
- **账户检测**：批量验证账号登录态与可用性，快速定位失效、限流或异常账号。

### 7. 客户端扩展管理（MCP & Skills）
- **MCP 管理**：集中查看、配置与同步各 AI 客户端的 MCP Server。
- **Skills 管理**：集中管理本地 Agent 技能（Skills），降低重复配置成本。

### 8. 代理管理（Proxy Management）
- 支持账号级独立代理、平台代理与统一代理配置。
- 集成 **Mihomo（Clash）** 独立进程配置语义（内核由用户自行下载或导入，安装包不内置），支持节点参数、分组、健康检查与故障转移。

### 9. 2FA 密钥库（MFA Vault）
- 本地加密保存 TOTP / 2FA 密钥与查询历史（存储在应用数据目录的 `mfa_vault.sqlite` 中，密钥材料本地私有保存）。
- 支持快速搜索与一键复制动态验证码，辅助多账号登录验证。

### 10. 桌面悬浮卡片与系统托盘
- **悬浮卡片（Floating Card）**：精简透明置顶小窗，实时查看当前账号配额状态并快速切号。
- **系统托盘**：后台常驻，右键托盘菜单即可快速浏览与切换各平台账号。

### 11. 实时日志查看器（Log Viewer）
- 内置实时日志抽屉/弹窗，支持按级别（`ALL` / `INFO` / `WARN` / `ERROR`）筛选、关键词与正则表达式搜索、行数限制调整与一键打开日志目录。

### 12. 自动化联动（WebSocket / CLI / 本机 MCP & Skill）
- **本机 WebSocket API**：默认仅监听 `127.0.0.1:19528`（可在设置中关闭或更改端口），支持通过 `request.switch_account` 等指令与外部插件联动切换账号。
- **命令行工具（`cockpit-cli`）**：源码包含 `cockpit-cli` crate，支持 `--json` 输出查询平台、账号、配额、切号以及管理 Codex API 服务成员。
- **本机 MCP & Skill**：可通过 `cockpit-cli mcp` 接入 AI 客户端，或导出 `skills/cockpit-local/SKILL.md` 实现用自然语言查询与切换本地 AI 账号。

### 13. 通用设置、外观与数据管理
- **iOS 26 外观定制**：支持浅色 / 深色 / 跟随系统主题、界面缩放、减少动态效果、内置渐变皮肤（默认 / 雾蓝 / 森林 / 暮紫 / 暖沙）及自定义本地背景图片（支持 JPG / PNG / WebP）。
- **多语言支持**：内置 18 种语言界面。
- **灵活的备份与路径管理**：自定义备份目录、定时备份与行为快照、自定义各平台客户端启动路径与自动刷新间隔。
- **平台布局定制**：侧边栏经典/现代双布局模式，支持自由拖拽排序、分组与隐藏不需要的平台。

---

## 下载与使用（Windows 免安装版）

前往本仓库的 [**Releases**](https://github.com/gdSHAY/ai-multi-account-manager/releases) 下载：

- `RYB-Switch_1.7.2_x64-portable.zip`（约 55.6 MB，静态链接 VC++ 运行库，解压即用）
  - SHA-256：`B1374DA8CF991026F16F75B8D16C08A3B843180FF9FCE32C5E3D9A2C69C577F9`

**运行环境要求**：
- Windows 10 / 11（64 位），**无需额外安装 Visual C++ Redistributable**（已启用 `+crt-static` 静态链接）
- 系统内置 **Microsoft Edge WebView2 Runtime**（Windows 11 默认已自带）

**使用说明**：
1. 解压压缩包到任意目录（不要放在无写入权限的系统目录）。
2. 双击运行 `RYB-Switch.exe` 即可启动，无需安装。
3. 所有账号数据与配置默认保存在当前用户的 `~/.cockpit_tools` 目录（可通过环境变量 `COCKPIT_TOOLS_DATA_DIR` 自定义），不会随便携包文件夹迁移或丢失。

---

## 安全性与隐私说明

- **纯本地桌面工具**：无需注册任何第三方账号，也不将你的账号列表上传到任何自建云端服务器。
- **默认数据路径**：
  - `~/.cockpit_tools`：账号库、公共配置、日志、备份与实例配置（与上游 Cockpit Tools 兼容）。
  - `~/.codex` / `~/.grok` / `~/.zcode/v2`：对应官方客户端自身的当前登录文件。
  - `mfa_vault.sqlite`：2FA 密钥库，本地加密存储。
  - WebView 状态目录：`%LOCALAPPDATA%\com.ryb.switch`。
- **网络访问**：仅在你执行 OAuth 登录、Token 刷新、配额查询等操作时请求对应平台官方接口；无内置推广、无远程广告、无中转站上报。
- **WebSocket 安全**：默认仅绑定本机回环地址 `127.0.0.1`，不使用插件联动时可在设置中关闭。
- **安全提醒**：
  - Grok CLI 的 `auth.json` token 按官方格式明文保存，请依赖系统账户权限保护，切勿直接分享用户目录。
  - 脱敏导出文件不含登录 token，不可替代完整凭据备份。

---

## 从源码构建

### 环境要求
- Node.js 18+ / npm 9+
- Rust（stable-msvc 工具链，Windows 需 MSVC Build Tools + Windows SDK）

### 命令

```bash
# 安装依赖
npm install

# 类型检查
npm run typecheck

# 仅构建前端
npm run build

# 启动开发模式
npm run tauri dev

# 构建 Release 主程序（跳过安装包，仅生成 exe）
npx tauri build --no-bundle
```

> **源码构建 OAuth 说明**：为符合 GitHub 密钥保护规范，本仓库源码已移除硬编码的 Google OAuth Client ID/Secret，改为编译期环境变量读取（未设置时默认为空字符串）。从源码自行编译且需要 Antigravity / Gemini 桌面版 OAuth 登录时，请在构建前注入：
> `ANTIGRAVITY_OAUTH_CLIENT_ID`、`ANTIGRAVITY_OAUTH_CLIENT_SECRET`、`GEMINI_DESKTOP_OAUTH_CLIENT_ID`、`GEMINI_DESKTOP_OAUTH_CLIENT_SECRET`。
> 直接使用 Releases 中的免安装便携包则开箱即用。

---

## 致谢

本项目基于开源项目 **[jlcodes99/cockpit-tools](https://github.com/jlcodes99/cockpit-tools)** 进行二次定制与界面重构，液态毛玻璃组件使用 **[0kzh/glisse](https://github.com/0kzh/glisse)**，Windows 商店版 Muse 多账号隔离切换与代理转发机制参考 **[MRtianchao/MuseDock](https://github.com/MRtianchao/MuseDock)**（MIT）。

同时感谢上游项目参考与集成的开源项目：
- [lbjlaq/Antigravity-Manager](https://github.com/lbjlaq/Antigravity-Manager)
- [router-for-me/CLIProxyAPI](https://github.com/router-for-me/CLIProxyAPI)（MIT）
- [farion1231/cc-switch](https://github.com/farion1231/cc-switch)
- [MetaCubeX/mihomo](https://github.com/MetaCubeX/mihomo)
- [Electron](https://github.com/electron/electron)

---

## 许可证与免责声明

本项目遵循上游的 **[CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/deed.zh-hans)** 许可协议（署名-非商业性使用-相同方式共享）。

- 允许个人学习、研究与非商业场景下的使用、修改与相同方式分享（需保留原作者署名）。
- 未获书面商业授权前，禁止任何商业用途。
- 本项目仅供个人学习与效率工具研究使用，使用前请遵守各 AI 平台的服务条款与当地法律法规，风险由使用者自行承担。
