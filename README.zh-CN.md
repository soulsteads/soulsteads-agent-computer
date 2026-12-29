# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

本译文仅用于阅读参考；英文 README 为权威版本。文档及实际界面可能仍为英文。

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**让智能体拥有自己的工作空间，而不是占用你的环境。**

Agent Computer 为兼容的智能体提供持久的 Linux 工作空间，用于存放输入文件、草稿与最终成果。今天停止工作空间，明天无需原始聊天即可继续处理报告。你可以分别授予执行命令、操作浏览器和访问已保存文件的权限。

**Linux 早期开发者预览。** 完整桌面访问仍在开发中。

**[安装 CLI](#install-the-cli) · [开始之前](#before-you-start) · [创建工作空间](#create-your-persistent-workspace) · [查看浏览器查看器](#see-the-browser-handoff) · [指南](#guides)**

<a id="see-the-browser-handoff"></a>
## 查看浏览器交接过程

**查看器是 Podman 的实验性功能。** 请先[确认 Chromium 能否在工作空间中启用沙箱的情况下正常运行](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)。在我们的测试中，使用默认配置的无根模式 Podman 和 Docker 都无法启动 Chromium。我们尚未验证容器内浏览器的实时控制权交接。

在受支持的 Linux 主机上，[KVM 离线浏览器预览版](docs/microvm.md#use-the-browser-from-an-mcp-client)可通过 MCP 提供浏览器工具。查看器需要 Podman。

![Agent Computer 桌面浏览器查看器处于手动控制模式，显示示例退货报告和 Return to agent 按钮。](docs/screenshots/browser-handoff-desktop.png)

*桌面浏览器查看器截图，使用示例报告和本地测试工作空间。*

<a id="what-you-can-do-with-it"></a>
## 你可以用它做什么

<a id="pick-up-a-report-tomorrow"></a>
### 明天继续处理报告

给智能体一份 CSV 文件，并请它在旁边保存一份简短报告。完成后停止工作空间。第二天重启，打开保存的报告，或让新会话修改它。即使没有原始聊天记录，你仍然可以取回文件。工作空间保留的是文件，不是智能体对聊天的记忆。

<a id="check-the-same-page-your-agent-sees"></a>
### 查看智能体正在看的页面

如果 Chromium 在启用沙箱的情况下可以正常运行，请让智能体打开已保存的 HTML 报告并检查排版。[Podman 预览版](#see-the-browser-handoff)的设计目标是让你查看本地页面、接管操作，再将同一个标签页交还给智能体。

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### 交付成果而不交出整台计算机

假设第二个智能体只需审查报告。将它连接到工作空间，仅赋予读取该指定文件的权限，而不授予执行命令的权限。默认可以查看工作空间状态；运行命令、使用浏览器和读取已保存成果分别需要独立权限。

*属于 [Soulsteads 团队智能体基础设施](https://github.com/soulsteads/soulsteads)，可独立于智能体运行时使用。*

<a id="where-it-fits"></a>
## 适用场景

Agent Computer 可与现有智能体同时使用。你可以从命令行操作工作空间，也可以连接支持 MCP 的智能体。不需要 Soulsteads harness 或其他配套服务。此预览仅用于受信任的本地智能体和操作者。

此预览已实现本地 Linux 生命周期、受限的客户机命令 CLI，以及绑定工作空间的 stdio MCP 适配器。

<a id="before-you-start"></a>
## 开始之前

- **CLI 与工作空间主机:** CLI 为 Linux 和 macOS（x86-64 和 ARM64）提供安装包。工作空间本身需要配有受支持的无根 [Podman 或 Docker](docs/workspace-guide.md#use-docker-instead) 的 Linux；macOS CLI 不会为你部署该主机、容器引擎或虚拟机。尚未发布 Windows 安装包。
- **预览范围:** 仅供受信任的本地智能体与操作者使用。浏览器查看器是本地 Podman 预览；完整桌面访问以及各运行时与浏览器组合均有各自的限制。
- **检查主机:** 安装后运行 `agent-computer --version`，然后在 Linux 工作空间主机上运行 `agent-computer doctor`。按照下文配置工作空间。

<a id="install-the-cli"></a>
## 安装 CLI

为你的主机[选择原生压缩包或 Debian 安装包](packaging/README.md)。安装器不会修改引擎或工作空间设置。

无需克隆仓库即可安装已发布的 CLI：

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

安装器选择最新稳定发行版，对照发布清单检查选定的压缩包，并安装至 `~/.soulsteads/bin`。其他安装方式和离线使用方法见[发布版验证和 Homebrew](packaging/README.md#homebrew)。

重新运行同一安装程序即可更新标准位置中已验证的 CLI，不会改动工作区或正在运行的会话。若要选择指定版本，请在 `bash` 后添加 `-s -- --version v0.3.0`。只有在确认要替换无法验证的现有文件时，才使用 `-s -- --replace`。

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## 创建持久工作空间

安装已发布的 CLI 后，在你自己的 Linux 主机上[设置一个具名工作空间](docs/workspace-guide.md#create-your-persistent-workspace)。使用无根 Podman 或 Docker，准备智能体所需的镜像，并跨会话复用该工作空间。可选的 KVM microVM 预览需要兼容的 Linux 主机和由操作者预先准备的客户机。

**首次成功验证:** 执行 `init` 和 `start` 后，检查工作空间状态是否为 `running`。保存文件，停止工作空间，再次打开并确认文件仍然存在。运行状态仅验证工作空间生命周期，不代表浏览器已就绪。

<a id="guides"></a>
## 指南

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Docker 设置](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[连接 MCP 客户端](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[检查离线浏览器并准备使用查看器](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[断开连接后恢复任务](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [传入文件并取回成果](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [路线图](ROADMAP.md) · [打包](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
