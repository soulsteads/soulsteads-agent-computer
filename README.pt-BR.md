# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

Esta tradução facilita a leitura; o README em inglês é a versão canônica. A documentação e a interface podem estar em inglês.

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**Dê aos agentes um espaço de trabalho próprio, não o seu.**

Agent Computer oferece a agentes compatíveis um espaço de trabalho Linux persistente para arquivos de entrada, rascunhos e resultados. Pare o espaço hoje e retome o relatório amanhã sem precisar da conversa original. Você concede permissões separadas para comandos, operações do navegador e arquivos salvos.

**Prévia inicial para desenvolvedores Linux.** O acesso completo ao desktop ainda está em desenvolvimento.

**[Instale a CLI](#install-the-cli) · [Antes de começar](#before-you-start) · [Crie um espaço de trabalho](#create-your-persistent-workspace) · [Veja o visualizador do navegador](#see-the-browser-handoff) · [Guias](#guides)**

<a id="see-the-browser-handoff"></a>
## Veja a transferência de controle do navegador

**O visualizador é um recurso experimental do Podman.** [Primeiro, verifique se o Chromium funciona no espaço de trabalho com a sandbox ativada](docs/workspace-guide.md#work-with-a-browser-inside-the-computer). O Chromium não iniciou em nossos testes com as configurações padrão do Podman e do Docker no modo rootless. Ainda não verificamos a transferência de controle ao vivo em um contêiner.

Em hosts Linux compatíveis, a [prévia do navegador offline com KVM](docs/microvm.md#use-the-browser-from-an-mcp-client) oferece ferramentas de navegação via MCP. O visualizador requer o Podman.

![Visualizador de navegador do Agent Computer no desktop sob controle manual, mostrando um exemplo de relatório de devoluções e o botão Return to agent](docs/screenshots/browser-handoff-desktop.png)

*Captura de desktop do visualizador de navegador com um relatório de exemplo e um espaço de trabalho local de teste.*

<a id="what-you-can-do-with-it"></a>
## O que você pode fazer

<a id="pick-up-a-report-tomorrow"></a>
### Retome um relatório amanhã

Entregue um CSV ao agente e peça para ele salvar um relatório curto ao lado do arquivo. Pare o espaço de trabalho quando terminar. Amanhã, reinicie-o e abra o relatório salvo ou peça a uma nova sessão que faça a revisão. Você não precisa do chat original para recuperar o arquivo. O espaço de trabalho preserva os arquivos, não a memória da conversa do agente.

<a id="check-the-same-page-your-agent-sees"></a>
### Confira a mesma página que seu agente vê

Se o Chromium funcionar com a sandbox ativada, peça ao agente para abrir um relatório HTML salvo e conferir o layout. A [prévia do Podman](#see-the-browser-handoff) foi projetada para que você examine a página local, assuma o controle e devolva a mesma aba ao agente.

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### Entregue um resultado sem entregar o computador inteiro

Imagine que um segundo agente só precise revisar o relatório. Conecte-o a esse espaço de trabalho com permissão para ler aquele arquivo específico, sem conceder acesso a comandos. O status do espaço de trabalho está disponível por padrão; executar comandos, usar o navegador e ler resultados salvos são permissões distintas.

*Parte da [infraestrutura de agentes em equipe da Soulsteads](https://github.com/soulsteads/soulsteads); funciona independentemente do runtime do agente.*

<a id="where-it-fits"></a>
## Onde ele se encaixa

Use Agent Computer junto com um agente que você já executa. Você pode operar espaços de trabalho pela linha de comando ou conectar um agente compatível com MCP. Não é necessário um harness Soulsteads nem um serviço complementar. Use esta prévia com agentes locais e operadores de confiança.

O ciclo de vida local em Linux, a CLI de comandos do convidado com escopo limitado e o adaptador MCP via stdio vinculado ao espaço de trabalho estão implementados nesta prévia.

<a id="before-you-start"></a>
## Antes de começar

- **CLI versus host do espaço de trabalho:** A CLI é empacotada para Linux e macOS (x86-64 e ARM64). O próprio espaço de trabalho precisa de Linux com [Podman ou Docker](docs/workspace-guide.md#use-docker-instead) compatível sem privilégios de root; a CLI do macOS não provisiona esse host, mecanismo ou VM. Não há pacote para Windows.
- **Escopo da prévia:** Use com agentes locais e operadores de confiança. O visualizador do navegador é uma prévia local para Podman; o acesso completo ao desktop e as combinações específicas de runtime e navegador têm limites próprios.
- **Verifique o host:** execute `agent-computer --version` após a instalação e depois `agent-computer doctor` no host Linux do espaço de trabalho. Siga a configuração abaixo.

<a id="install-the-cli"></a>
## Instale a CLI

[Escolha um arquivo nativo ou pacote Debian](packaging/README.md) para seu host. O instalador não altera as configurações do mecanismo ou do espaço de trabalho.

Instale a CLI publicada sem clonar o repositório:

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

O instalador seleciona a versão estável mais recente, verifica o arquivo selecionado em relação ao manifesto da versão e instala em `~/.soulsteads/bin`. Consulte [verificação da versão e Homebrew](packaging/README.md#homebrew) para alternativas e uso offline.

Execute o mesmo instalador novamente para atualizar uma CLI verificada no local padrão. Os espaços de trabalho e sessões em execução são preservados. Acrescente `-s -- --version v0.3.0` após `bash` para escolher uma versão exata. Use `-s -- --replace` somente se decidir substituir um arquivo existente que não pode ser verificado.

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## Crie seu espaço de trabalho persistente

Depois de instalar a CLI publicada, [configure um espaço de trabalho com nome](docs/workspace-guide.md#create-your-persistent-workspace) no seu próprio host Linux. Use Podman ou Docker sem privilégios de root, forneça a imagem de que seu agente precisa e reutilize o mesmo espaço entre sessões. A prévia opcional de KVM microVM requer host Linux compatível e sistema convidado preparado pelo operador.

**Primeiro sucesso:** após `init` e `start`, confira se o estado do espaço de trabalho é `running`. Salve um arquivo, pare o espaço e reabra-o para verificar se o arquivo permanece. O estado em execução confirma o ciclo de vida do espaço, não que o navegador esteja pronto.

<a id="guides"></a>
## Guias

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Configuração do Docker](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Conecte um cliente MCP](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Verificar o navegador offline e preparar o visualizador](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Recupere uma tarefa após desconexão](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Envie arquivos e recupere resultados](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Roadmap](ROADMAP.md) · [Empacotamento](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
