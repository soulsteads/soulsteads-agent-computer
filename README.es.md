# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

Esta traducción es una ayuda de lectura; el README en inglés es la versión canónica. La documentación y la interfaz pueden estar en inglés.

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**Dales a los agentes su propio espacio de trabajo, no el tuyo.**

Agent Computer proporciona a los agentes compatibles un espacio de trabajo Linux persistente para archivos de entrada, borradores y resultados. Detén el espacio hoy y retoma el informe mañana sin necesitar el chat original. Concede permisos por separado para los comandos, las operaciones del navegador y los archivos guardados.

**Versión preliminar para desarrolladores de Linux en fase inicial.** El acceso completo al escritorio sigue en desarrollo.

**[Instala la CLI](#install-the-cli) · [Antes de empezar](#before-you-start) · [Crea un espacio de trabajo](#create-your-persistent-workspace) · [Consulta el visor del navegador](#see-the-browser-handoff) · [Guías](#guides)**

<a id="see-the-browser-handoff"></a>
## Consulta el traspaso del navegador

**El visor es una función experimental de Podman.** [Comprueba primero que Chromium funcione con el aislamiento activo en tu espacio de trabajo](docs/workspace-guide.md#work-with-a-browser-inside-the-computer). Chromium no arrancó en nuestras pruebas con Podman y Docker en modo rootless con la configuración predeterminada. Aún no hemos verificado el traspaso de control en directo dentro de un contenedor.

En sistemas Linux compatibles, la [vista previa del navegador sin conexión con KVM](docs/microvm.md#use-the-browser-from-an-mcp-client) ofrece herramientas de navegación mediante MCP. El visor requiere Podman.

![Visor del navegador de Agent Computer en escritorio bajo control manual, con un informe de devoluciones de ejemplo y el botón Return to agent](docs/screenshots/browser-handoff-desktop.png)

*Captura de escritorio del visor del navegador con un informe de ejemplo y un espacio de trabajo local de prueba.*

<a id="what-you-can-do-with-it"></a>
## Qué puedes hacer

<a id="pick-up-a-report-tomorrow"></a>
### Retomar un informe mañana

Entrega al agente un CSV y pídele que guarde un informe breve junto al archivo. Detén el espacio de trabajo al terminar. Mañana, reinícialo y abre el informe guardado o pide a una nueva sesión que lo revise. No necesitas el chat original para recuperar el archivo. El espacio conserva los archivos, no la memoria de la conversación del agente.

<a id="check-the-same-page-your-agent-sees"></a>
### Comprobar la misma página que ve tu agente

Si Chromium funciona con el aislamiento activo, pide al agente que abra un informe HTML guardado y compruebe su diseño. La [vista previa de Podman](#see-the-browser-handoff) está pensada para que revises la página local, tomes el control y devuelvas la misma pestaña al agente.

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### Entregar un resultado sin ceder todo el ordenador

Supón que un segundo agente solo necesita revisar el informe. Conéctalo a ese espacio con permiso para leer ese archivo específico, sin darle acceso a los comandos. El estado del espacio de trabajo está disponible por defecto; ejecutar comandos, usar el navegador y leer resultados guardados son permisos separados.

*Parte de [la infraestructura de agentes en equipo de Soulsteads](https://github.com/soulsteads/soulsteads); funciona independientemente del entorno de ejecución del agente.*

<a id="where-it-fits"></a>
## Dónde encaja

Usa Agent Computer junto a un agente que ya utilices. Puedes operar los espacios de trabajo desde la línea de comandos o conectar un agente compatible con MCP. No se requiere ningún harness de Soulsteads ni un servicio complementario. Usa esta versión preliminar con agentes locales y operadores de confianza.

El ciclo de vida local en Linux, la CLI de comandos de invitado de alcance limitado y el adaptador MCP por stdio vinculado al espacio de trabajo están implementados en esta versión preliminar.

<a id="before-you-start"></a>
## Antes de empezar

- **CLI frente a equipo anfitrión del espacio de trabajo:** La CLI está empaquetada para Linux y macOS (x86-64 y ARM64). El propio espacio de trabajo requiere Linux con [Podman o Docker](docs/workspace-guide.md#use-docker-instead) compatibles y sin privilegios de root; la CLI de macOS no aprovisiona ese equipo, motor o máquina virtual. No se publica un paquete para Windows.
- **Alcance de la versión preliminar:** Utilízala con agentes locales y operadores de confianza. El visor del navegador es una vista previa local para Podman; el acceso completo al escritorio y las combinaciones concretas de entorno de ejecución y navegador tienen límites propios.
- **Comprueba el equipo anfitrión:** ejecuta `agent-computer --version` tras instalarlo, y después `agent-computer doctor` en el equipo Linux que aloja el espacio de trabajo. Sigue los pasos de configuración indicados más abajo.

<a id="install-the-cli"></a>
## Instala la CLI

[Elige un archivo nativo o un paquete Debian](packaging/README.md) para tu equipo. El instalador no modifica la configuración de tu motor ni de los espacios de trabajo.

Instala la CLI publicada sin clonar el repositorio:

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

El instalador selecciona la última versión estable, comprueba el archivo elegido contra el manifiesto de la versión e instala en `~/.soulsteads/bin`. Consulta [verificación de la versión y Homebrew](packaging/README.md#homebrew) para ver alternativas y uso sin conexión.

Vuelve a ejecutar el mismo instalador para actualizar una CLI verificada en la ruta habitual. Los espacios de trabajo y las sesiones en ejecución se conservan. Añade `-s -- --version v0.3.0` después de `bash` para elegir una versión exacta. Usa `-s -- --replace` solo si decides reemplazar un archivo existente que no se puede verificar.

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## Crea tu espacio de trabajo persistente

Después de instalar la CLI publicada, [configura un espacio de trabajo con nombre](docs/workspace-guide.md#create-your-persistent-workspace) en tu propio equipo Linux. Usa Podman o Docker sin privilegios de root, proporciona la imagen que tu agente necesita y reutiliza ese espacio entre sesiones. La versión preliminar opcional de KVM microVM requiere un equipo Linux compatible y un sistema invitado preparado por el operador.

**Primera comprobación:** después de `init` y `start`, comprueba que el estado del espacio de trabajo sea `running`. Guarda un archivo, detén el espacio y vuelve a abrirlo para comprobar que el archivo sigue ahí. El estado en ejecución confirma el ciclo de vida del espacio, no que el navegador esté listo.

<a id="guides"></a>
## Guías

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Configuración de Docker](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Conecta un cliente MCP](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Comprobar el navegador sin conexión y preparar el visor](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Recupera un trabajo tras una desconexión](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Introduce archivos y recupera resultados](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Hoja de ruta](ROADMAP.md) · [Empaquetado](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
