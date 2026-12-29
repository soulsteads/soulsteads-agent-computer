# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

Перевод предназначен для удобства чтения; каноническая версия — английский README. Документация и интерфейс могут оставаться на английском.

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**Дайте агентам собственное рабочее пространство, а не своё.**

Agent Computer предоставляет совместимым агентам постоянное рабочее пространство Linux для исходных данных, черновиков и готовых файлов. Остановите его сегодня и продолжите работу над отчётом завтра без исходного чата. Для команд, действий в браузере и доступа к сохранённым файлам вы выдаёте отдельные разрешения.

**Ранняя предварительная версия для разработчиков Linux.** Полноценный доступ к рабочему столу ещё разрабатывается.

**[Установить CLI](#install-the-cli) · [Перед началом](#before-you-start) · [Создать рабочее пространство](#create-your-persistent-workspace) · [Посмотреть средство просмотра браузера](#see-the-browser-handoff) · [Руководства](#guides)**

<a id="see-the-browser-handoff"></a>
## Посмотрите передачу управления браузером

**Просмотр браузера — экспериментальная функция Podman.** [Сначала проверьте, работает ли Chromium с включённой песочницей в вашем рабочем пространстве](docs/workspace-guide.md#work-with-a-browser-inside-the-computer). В наших тестах Chromium не запустился в Podman и Docker в режиме rootless со стандартными настройками. Передачу управления браузером в реальном времени внутри контейнера пока подтвердить не удалось.

На поддерживаемых хостах Linux [предварительная версия автономного браузера в KVM](docs/microvm.md#use-the-browser-from-an-mcp-client) предоставляет инструменты браузера через MCP. Для просмотра нужен Podman.

![Настольный просмотр браузера Agent Computer в режиме ручного управления показывает пример отчёта о возвратах и кнопку Return to agent](docs/screenshots/browser-handoff-desktop.png)

*Снимок настольного просмотра браузера с примером отчёта и локальным тестовым рабочим пространством.*

<a id="what-you-can-do-with-it"></a>
## Что можно делать

<a id="pick-up-a-report-tomorrow"></a>
### Продолжить работу над отчётом завтра

Передайте агенту CSV-файл и попросите сохранить рядом краткий отчёт. По завершении остановите рабочее пространство. Завтра запустите его снова и откройте отчёт или попросите новый сеанс внести изменения. Исходный чат для получения файла не нужен. Рабочее пространство сохраняет файлы, а не память агента о разговоре.

<a id="check-the-same-page-your-agent-sees"></a>
### Проверить ту же страницу, которую видит агент

Если Chromium работает с включённой песочницей, попросите агента открыть сохранённый HTML-отчёт и проверить его оформление. [Предварительная версия для Podman](#see-the-browser-handoff) предназначена для просмотра локальной страницы, перехвата управления и возврата той же вкладки агенту.

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### Передать результат, не предоставляя доступ ко всему компьютеру

Допустим, второму агенту нужно проверить только отчёт. Подключите его к рабочему пространству с разрешением на чтение конкретного файла, но без доступа к выполнению команд. Состояние рабочего пространства доступно по умолчанию; выполнение команд, использование браузера и чтение сохранённых результатов — отдельные разрешения.

*Часть [инфраструктуры Soulsteads для команд агентов](https://github.com/soulsteads/soulsteads); работает независимо от среды выполнения агента.*

<a id="where-it-fits"></a>
## Когда это полезно

Используйте Agent Computer вместе с уже работающим агентом. Управляйте рабочими пространствами из командной строки или подключайте агента с поддержкой MCP. Ни среда выполнения Soulsteads, ни сопутствующий сервис не нужны. Используйте эту предварительную версию только с доверенными локальными агентами и операторами.

В этой предварительной версии реализованы локальный жизненный цикл Linux, CLI с ограниченным набором гостевых команд и адаптер stdio MCP, привязанный к рабочему пространству.

<a id="before-you-start"></a>
## Перед началом

- **CLI и хост рабочего пространства:** CLI поставляется для Linux и macOS (x86-64 и ARM64). Само рабочее пространство требует Linux с поддерживаемым [Podman или Docker](docs/workspace-guide.md#use-docker-instead) без root; CLI macOS не подготавливает этот хост, движок или виртуальную машину. Пакет для Windows не опубликован.
- **Область предварительной версии:** Используйте с доверенными локальными агентами и операторами. Средство просмотра браузера — локальная предварительная версия для Podman; полноценный доступ к рабочему столу и отдельные сочетания среды выполнения и браузера имеют свои ограничения.
- **Проверьте хост:** после установки выполните `agent-computer --version`, а затем `agent-computer doctor` на Linux-хосте рабочего пространства. Следуйте инструкциям настройки ниже.

<a id="install-the-cli"></a>
## Установить CLI

[Выберите нативный архив или пакет Debian](packaging/README.md) для своего хоста. Установщик не меняет настройки движка и рабочего пространства.

Установите опубликованную CLI без клонирования репозитория:

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

Установщик выбирает последний стабильный релиз, проверяет выбранный архив по манифесту релиза и устанавливает в `~/.soulsteads/bin`. Альтернативные варианты и автономное использование описаны в разделе [Проверка релиза и Homebrew](packaging/README.md#homebrew).

Повторно запустите тот же установщик, чтобы обновить проверенный CLI в стандартном каталоге. Рабочие пространства и запущенные сеансы сохраняются. Для выбора точной версии добавьте после `bash` параметр `-s -- --version v0.3.0`. Используйте `-s -- --replace`, только если осознанно хотите заменить существующий файл, который нельзя проверить.

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## Создать постоянное рабочее пространство

После установки опубликованной CLI [настройте именованное рабочее пространство](docs/workspace-guide.md#create-your-persistent-workspace) на собственном Linux-хосте. Используйте Podman или Docker без прав root, предоставьте нужный агенту образ и повторно используйте рабочее пространство между сеансами. Дополнительная предварительная возможность KVM microVM требует совместимого Linux-хоста и гостевой системы, подготовленной оператором.

**Первый успешный результат:** после `init` и `start` проверьте состояние рабочего пространства `running`. Сохраните файл, остановите пространство и откройте его снова, чтобы убедиться, что файл сохранился. Состояние запуска подтверждает жизненный цикл пространства, а не готовность браузера.

<a id="guides"></a>
## Руководства

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Настройка Docker](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Подключить клиент MCP](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Проверить автономный браузер и подготовиться к просмотру](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Восстановить задание после обрыва связи](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Добавить файлы и получить результаты](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [План развития](ROADMAP.md) · [Упаковка](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
