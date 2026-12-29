# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

Diese Übersetzung dient als Lesehilfe; die englische README ist maßgeblich. Dokumentation und Benutzeroberfläche können auf Englisch vorliegen.

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**Gib Agenten ihren eigenen Arbeitsbereich, nicht deinen.**

Agent Computer stellt kompatiblen Agenten einen dauerhaften Linux-Arbeitsbereich für Eingabedaten, Entwürfe und fertige Dateien zur Verfügung. Stoppe ihn heute und arbeite morgen am Bericht weiter, ohne den ursprünglichen Chat zu benötigen. Für Befehle, Browseraktionen und gespeicherte Dateien vergibst du getrennte Berechtigungen.

**Frühe Entwicklervorschau für Linux.** Der vollständige Desktop-Zugriff ist noch in Entwicklung.

**[CLI installieren](#install-the-cli) · [Vor dem Start](#before-you-start) · [Arbeitsbereich erstellen](#create-your-persistent-workspace) · [Browser-Viewer ansehen](#see-the-browser-handoff) · [Anleitungen](#guides)**

<a id="see-the-browser-handoff"></a>
## Browser-Übergabe ansehen

**Der Viewer ist eine experimentelle Podman-Funktion.** [Prüfe zuerst, ob Chromium mit aktiver Sandbox im Arbeitsbereich läuft](docs/workspace-guide.md#work-with-a-browser-inside-the-computer). In unseren Tests mit den Standardeinstellungen von Podman und Docker im Rootless-Modus startete Chromium nicht. Eine Live-Übergabe im Container konnten wir bisher nicht bestätigen.

Auf unterstützten Linux-Hosts bietet die [Offline-Browservorschau mit KVM](docs/microvm.md#use-the-browser-from-an-mcp-client) Browserwerkzeuge über MCP. Der Viewer benötigt Podman.

![Desktop-Browser-Viewer von Agent Computer unter manueller Kontrolle, mit einem Beispiel für einen Retourenbericht und der Schaltfläche Return to agent](docs/screenshots/browser-handoff-desktop.png)

*Desktop-Aufnahme des Browser-Viewers mit einem Beispielbericht und einem lokalen Testarbeitsbereich.*

<a id="what-you-can-do-with-it"></a>
## Was du damit tun kannst

<a id="pick-up-a-report-tomorrow"></a>
### Morgen an einem Bericht weiterarbeiten

Gib einem Agenten eine CSV-Datei und bitte ihn, daneben einen kurzen Bericht zu speichern. Halte den Arbeitsbereich an, wenn du fertig bist. Starte ihn morgen erneut und öffne den gesicherten Bericht oder lass ihn von einer neuen Sitzung überarbeiten. Du brauchst den ursprünglichen Chat nicht, um die Datei zurückzubekommen. Der Arbeitsbereich bewahrt Dateien auf, nicht die Erinnerung des Agenten an das Gespräch.

<a id="check-the-same-page-your-agent-sees"></a>
### Dieselbe Seite wie dein Agent prüfen

Wenn Chromium mit aktiver Sandbox läuft, kannst du den Agenten bitten, einen gespeicherten HTML-Bericht zu öffnen und das Layout zu prüfen. Die [Podman-Vorschau](#see-the-browser-handoff) ist dafür gedacht, dass du die lokale Seite prüfst, die Steuerung übernimmst und denselben Tab zurückgibst.

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### Ein Ergebnis übergeben, ohne den ganzen Rechner freizugeben

Angenommen, ein zweiter Agent soll nur den Bericht prüfen. Verbinde ihn mit dem Arbeitsbereich und berechtige ihn zum Lesen genau dieser Datei, ohne Zugriff auf Befehle zu gewähren. Der Status des Arbeitsbereichs ist standardmäßig verfügbar; das Ausführen von Befehlen, die Browser-Nutzung und das Lesen gespeicherter Ergebnisse erfordern getrennte Berechtigungen.

*Teil der [Soulsteads-Infrastruktur für Agententeams](https://github.com/soulsteads/soulsteads); funktioniert unabhängig von der Agentenlaufzeit.*

<a id="where-it-fits"></a>
## Einsatzbereich

Verwende Agent Computer zusammen mit einem Agenten, den du bereits betreibst. Du kannst Arbeitsbereiche über die Kommandozeile verwalten oder einen MCP-fähigen Agenten verbinden. Es sind weder ein Soulsteads-Harness noch ein zusätzlicher Dienst erforderlich. Diese Vorschau ist für vertrauenswürdige lokale Agenten und Betreiber gedacht.

Der lokale Linux-Lebenszyklus, die begrenzte CLI für Gastbefehle und der an den Arbeitsbereich gebundene stdio-MCP-Adapter sind in dieser Vorschau implementiert.

<a id="before-you-start"></a>
## Vor dem Start

- **CLI und Host des Arbeitsbereichs:** Die CLI ist für Linux und macOS (x86-64 und ARM64) paketiert. Der Arbeitsbereich selbst benötigt Linux mit unterstütztem Rootless-[Podman oder Docker](docs/workspace-guide.md#use-docker-instead); die macOS-CLI stellt weder diesen Host noch die Engine oder eine VM bereit. Es gibt kein veröffentlichtes Windows-Paket.
- **Vorschauumfang:** Nur mit vertrauenswürdigen lokalen Agenten und Betreibern verwenden. Der Browser-Viewer ist eine lokale Podman-Vorschau; vollständiger Desktop-Zugriff und einzelne Laufzeit-/Browserkombinationen haben jeweils eigene Grenzen.
- **Host prüfen:** Führe nach der Installation `agent-computer --version` und dann auf dem Linux-Arbeitsbereichshost `agent-computer doctor` aus. Folge der nachstehenden Einrichtung.

<a id="install-the-cli"></a>
## CLI installieren

[Wähle ein natives Archiv oder Debian-Paket](packaging/README.md) für deinen Host. Der Installer ändert weder die Engine- noch die Arbeitsbereichseinstellungen.

Installiere die veröffentlichte CLI, ohne das Repository zu klonen:

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

Der Installer wählt die neueste stabile Version, prüft das ausgewählte Archiv anhand des Release-Manifests und installiert nach `~/.soulsteads/bin`. Alternativen und Offline-Nutzung findest du unter [Release-Prüfung und Homebrew](packaging/README.md#homebrew).

Führen Sie denselben Installer erneut aus, um eine verifizierte CLI am Standardpfad zu aktualisieren. Arbeitsbereiche und laufende Sitzungen bleiben erhalten. Mit `-s -- --version v0.3.0` nach `bash` wählen Sie eine bestimmte Version. Verwenden Sie `-s -- --replace` nur, wenn Sie eine nicht verifizierbare vorhandene Datei bewusst ersetzen möchten.

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## Deinen dauerhaften Arbeitsbereich erstellen

[Richte einen benannten Arbeitsbereich ein](docs/workspace-guide.md#create-your-persistent-workspace), nachdem du die veröffentlichte CLI installiert hast, auf deinem eigenen Linux-Host. Verwende Rootless Podman oder Docker, stelle das vom Agenten benötigte Image bereit und nutze den Arbeitsbereich über Sitzungen hinweg wieder. Die optionale KVM-microVM-Vorschau erfordert einen kompatiblen Linux-Host und ein vom Betreiber vorbereitetes Gastsystem.

**Erster Erfolg:** Prüfe nach `init` und `start`, ob der Arbeitsbereich den Status `running` hat. Speichere eine Datei, stoppe den Arbeitsbereich und öffne ihn erneut, um die Datei zu prüfen. Der laufende Status bestätigt den Lebenszyklus des Arbeitsbereichs, nicht die Bereitschaft des Browsers.

<a id="guides"></a>
## Anleitungen

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Docker einrichten](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Einen MCP-Client verbinden](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Offline-Browser prüfen und Viewer vorbereiten](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Einen Job nach Verbindungsabbruch wiederaufnehmen](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Dateien einbringen und Ergebnisse abrufen](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Roadmap](ROADMAP.md) · [Paketierung](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
