# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

この翻訳は閲覧用です。英語版 README が正本です。ドキュメントや実際の画面は英語の場合があります。

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**エージェントには、自分専用のワークスペースを。あなたの環境を渡す必要はありません。**

Agent Computer は対応エージェントに、入力ファイル、下書き、完成ファイルを保存できる永続的な Linux ワークスペースを提供します。今日停止しても、元のチャットなしで翌日にレポート作成を再開できます。コマンド、ブラウザー操作、保存ファイルへのアクセスには、個別に権限を付与します。

**Linux 向け初期開発者プレビュー。** 完全なデスクトップアクセスはまだ開発中です。

**[CLI をインストール](#install-the-cli) · [はじめる前に](#before-you-start) · [ワークスペースを作成](#create-your-persistent-workspace) · [ブラウザービューアーを見る](#see-the-browser-handoff) · [ガイド](#guides)**

<a id="see-the-browser-handoff"></a>
## ブラウザー操作の引き継ぎを見る

**ビューアーは Podman 向けの実験的な機能です。** まず、[ワークスペースでサンドボックスを有効にしたまま Chromium が動作するか確認してください](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)。Podman と Docker のルートレスモードを標準設定でテストしたところ、Chromium は起動しませんでした。コンテナー内のブラウザーで操作を引き継げるかどうかは、まだ確認できていません。

対応する Linux ホストでは、[KVM のオフラインブラウザープレビュー](docs/microvm.md#use-the-browser-from-an-mcp-client)で MCP 経由のブラウザーツールを利用できます。ビューアーには Podman が必要です。

![手動操作モードの Agent Computer デスクトップブラウザービューアー。返品レポートのサンプルと Return to agent ボタンを表示。](docs/screenshots/browser-handoff-desktop.png)

*サンプルレポートとローカルのテストワークスペースを使用した、ブラウザービューアーのデスクトップ画面。*

<a id="what-you-can-do-with-it"></a>
## できること

<a id="pick-up-a-report-tomorrow"></a>
### 翌日にレポート作成を再開

エージェントに CSV を渡し、その隣に短いレポートを保存するよう依頼します。作業が終わったらワークスペースを停止します。翌日、再起動して保存済みのレポートを開くか、新しいセッションに修正を依頼できます。ファイルの取得に元のチャットは不要です。ワークスペースが保存するのはファイルであって、エージェントの会話の記憶ではありません。

<a id="check-the-same-page-your-agent-sees"></a>
### エージェントと同じページを確認

サンドボックスを有効にした状態で Chromium が動作する場合は、保存済みの HTML レポートを開いてレイアウトを確認するようエージェントに依頼します。[Podman 向けプレビュー](#see-the-browser-handoff)は、ローカルページを確認し、操作を引き継いだあと、同じタブをエージェントに返すための機能です。

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### コンピューター全体ではなく、成果物だけを渡す

別のエージェントにレポートだけを確認させる場合、そのワークスペース内の指定ファイルを読み取る権限だけを与えて接続します。コマンド実行権限は不要です。ワークスペースの状態は既定で利用可能ですが、コマンド実行、ブラウザー操作、保存済み成果物の読み取りは、それぞれ別の権限です。

*[Soulsteads のチームエージェント基盤](https://github.com/soulsteads/soulsteads)の一部。エージェントランタイムとは独立して動作します。*

<a id="where-it-fits"></a>
## 活用範囲

Agent Computer は既存のエージェントと併用できます。コマンドラインからワークスペースを操作することも、MCP 対応エージェントを接続することも可能です。Soulsteads のハーネスや関連サービスは必須ではありません。このプレビューは、信頼できるローカルエージェントと運用者向けです。

このプレビューでは、ローカル Linux でのライフサイクル、範囲が限定されたゲストコマンド CLI、ワークスペースに紐付く stdio MCP アダプターを実装済みです。

<a id="before-you-start"></a>
## はじめる前に

- **CLI とワークスペースのホスト:** CLI は Linux と macOS（x86-64 および ARM64）向けにパッケージ化されています。ワークスペース自体には、対応する rootless [Podman または Docker](docs/workspace-guide.md#use-docker-instead) を備えた Linux が必要です。macOS CLI はそのホスト、エンジン、VM を構築しません。Windows パッケージは公開されていません。
- **プレビューの範囲:** 信頼できるローカルエージェントと運用者が使用してください。ブラウザービューアーはローカル Podman プレビューです。完全なデスクトップアクセスや個々のランタイム／ブラウザーの組み合わせには個別の制限があります。
- **ホストを確認:** インストール後に `agent-computer --version` を、次に Linux ワークスペースホストで `agent-computer doctor` を実行します。以下のワークスペース設定に従ってください。

<a id="install-the-cli"></a>
## CLI のインストール

ホストに合った[ネイティブアーカイブまたは Debian パッケージを選択](packaging/README.md)してください。インストーラーはエンジンやワークスペースの設定を変更しません。

リポジトリをクローンせずに公開済み CLI をインストールできます：

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

インストーラーは最新の安定版リリースを選択し、選択したアーカイブをリリースマニフェストと照合して `~/.soulsteads/bin` にインストールします。ほかの方法やオフライン利用については[リリースの検証と Homebrew](packaging/README.md#homebrew)をご覧ください。

同じインストーラーを再実行すると、標準位置にある検証済み CLI を更新できます。ワークスペースや実行中のセッションはそのままです。特定のバージョンを選ぶには `bash` の後に `-s -- --version v0.3.0` を追加してください。検証できない既存ファイルを意図的に置き換える場合のみ `-s -- --replace` を使用します。

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## 永続ワークスペースを作成

公開済み CLI をインストールしたら、自分の Linux ホストで[名前付きワークスペースを設定](docs/workspace-guide.md#create-your-persistent-workspace)します。rootless Podman または Docker を使用し、エージェントに必要なイメージを用意して、そのワークスペースをセッション間で再利用します。オプションの KVM microVM プレビューには、対応する Linux ホストと運用者が準備したゲストが必要です。

**最初の成功確認:** `init` と `start` の後、ワークスペースの状態が `running` であることを確認します。ファイルを保存して停止し、再度開いてファイルが残っていることを確認してください。稼働状態はワークスペースのライフサイクルを検証するもので、ブラウザーの準備完了を示すものではありません。

<a id="guides"></a>
## ガイド

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Docker の設定](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[MCP クライアントを接続](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[オフラインブラウザーの動作確認とビューアーの準備](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[切断後にジョブを復旧](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [ファイルを持ち込み成果物を取得](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [ロードマップ](ROADMAP.md) · [パッケージング](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
