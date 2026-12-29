# Soulsteads Agent Computer

🌐 [English](README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Bahasa Indonesia](README.id.md) · [Русский](README.ru.md) · [Français](README.fr.md)

<!-- English source: README.md at 6b183cbd950b662df1cec78a8162532ff918fc00 (blob 4c8fbe5d6aa5a4406e2903341e5ffddb621ad16b). -->

Cette traduction facilite la lecture ; le README anglais fait foi. La documentation et l’interface peuvent être en anglais.

[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![GitHub Actions checks](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/soulsteads/soulsteads-agent-computer/actions/workflows/ci.yml)
[![Latest GitHub release](https://img.shields.io/github/v/release/soulsteads/soulsteads-agent-computer)](https://github.com/soulsteads/soulsteads-agent-computer/releases/latest)
![Status: early developer preview](https://img.shields.io/badge/status-early%20developer%20preview-yellow)

**Donnez aux agents leur propre espace de travail, pas le vôtre.**

Agent Computer fournit aux agents compatibles un espace de travail Linux persistant pour les fichiers d’entrée, brouillons et résultats. Arrêtez-le aujourd’hui et reprenez le rapport demain sans avoir besoin de la conversation d’origine. Vous accordez des autorisations distinctes pour les commandes, les opérations du navigateur et les fichiers enregistrés.

**Version préliminaire initiale pour développeurs Linux.** L’accès complet au bureau est encore en développement.

**[Installer la CLI](#install-the-cli) · [Avant de commencer](#before-you-start) · [Créer un espace de travail](#create-your-persistent-workspace) · [Voir le visualiseur du navigateur](#see-the-browser-handoff) · [Guides](#guides)**

<a id="see-the-browser-handoff"></a>
## Voir le transfert de contrôle du navigateur

**La visionneuse est une fonctionnalité expérimentale de Podman.** [Vérifiez d’abord que Chromium fonctionne dans votre espace de travail avec son bac à sable activé](docs/workspace-guide.md#work-with-a-browser-inside-the-computer). Lors de nos essais avec les réglages par défaut de Podman et Docker en mode rootless, Chromium n’a pas démarré. Nous n’avons pas encore pu valider le passage de relais en direct dans un conteneur.

Sur les hôtes Linux compatibles, l’[aperçu du navigateur hors ligne avec KVM](docs/microvm.md#use-the-browser-from-an-mcp-client) propose des outils de navigation via MCP. La visionneuse nécessite Podman.

![Visionneuse du navigateur Agent Computer sur ordinateur en contrôle manuel, avec un exemple de rapport de retours et le bouton Return to agent](docs/screenshots/browser-handoff-desktop.png)

*Capture d’écran de la visionneuse du navigateur sur ordinateur, avec un exemple de rapport et un espace de travail de test local.*

<a id="what-you-can-do-with-it"></a>
## Ce que vous pouvez faire

<a id="pick-up-a-report-tomorrow"></a>
### Reprendre un rapport demain

Donnez un CSV à un agent et demandez-lui d’enregistrer un bref rapport à côté du fichier. Arrêtez l’espace de travail quand vous avez terminé. Demain, redémarrez-le et ouvrez le rapport sauvegardé ou demandez à une nouvelle session de le réviser. Vous n’avez pas besoin de la conversation d’origine pour retrouver le fichier. L’espace de travail conserve les fichiers, et non la mémoire que l’agent a de la conversation.

<a id="check-the-same-page-your-agent-sees"></a>
### Vérifier la page que voit votre agent

Si Chromium fonctionne avec son bac à sable activé, demandez à l’agent d’ouvrir un rapport HTML enregistré et de vérifier sa mise en page. La [visionneuse Podman en version préliminaire](#see-the-browser-handoff) est conçue pour vous permettre de consulter la page locale, de prendre la main et de rendre le même onglet à l’agent.

<a id="hand-off-a-result-without-handing-over-the-whole-computer"></a>
### Transmettre un résultat sans céder tout l’ordinateur

Supposons qu’un second agent doive examiner uniquement le rapport. Connectez-le à cet espace de travail en lui donnant l’autorisation de lire ce fichier précis, sans lui donner accès aux commandes. L’état de l’espace de travail est accessible par défaut ; l’exécution de commandes, l’utilisation du navigateur et la lecture des résultats enregistrés relèvent d’autorisations distinctes.

*Fait partie de [l’infrastructure d’équipes d’agents Soulsteads](https://github.com/soulsteads/soulsteads) ; fonctionne indépendamment de l'environnement d’exécution de l’agent.*

<a id="where-it-fits"></a>
## Où l’utiliser

Utilisez Agent Computer aux côtés d’un agent que vous faites déjà fonctionner. Vous pouvez exploiter les espaces de travail depuis la ligne de commande ou connecter un agent compatible MCP. Aucun harness Soulsteads ni service complémentaire n’est nécessaire. Utilisez cette version préliminaire avec des agents locaux et des opérateurs de confiance.

Le cycle de vie local Linux, la CLI de commandes invitées à portée limitée et l’adaptateur MCP stdio lié à l’espace de travail sont implémentés dans cette version préliminaire.

<a id="before-you-start"></a>
## Avant de commencer

- **CLI et hôte de l’espace de travail:** La CLI est distribuée pour Linux et macOS (x86-64 et ARM64). L’espace de travail lui-même requiert Linux avec [Podman ou Docker](docs/workspace-guide.md#use-docker-instead) compatibles sans privilèges root ; la CLI macOS ne provisionne pas cet hôte, ce moteur ou une VM. Aucun paquet Windows n’est publié.
- **Portée de la version préliminaire:** Utilisez-la avec des agents locaux et des opérateurs de confiance. Le visualiseur du navigateur est un aperçu local pour Podman ; l’accès complet au bureau et les différentes combinaisons d'environnement d’exécution et de navigateur ont leurs propres limites.
- **Vérifier l’hôte:** exécutez `agent-computer --version` après l’installation, puis `agent-computer doctor` sur l’hôte Linux de l’espace de travail. Suivez la configuration ci-dessous.

<a id="install-the-cli"></a>
## Installer la CLI

[Choisissez une archive native ou un paquet Debian](packaging/README.md) pour votre hôte. L’installateur ne modifie pas les paramètres de votre moteur ou de vos espaces de travail.

Installez la CLI publiée sans cloner le dépôt :

```bash
curl -fsSL https://raw.githubusercontent.com/soulsteads/soulsteads-agent-computer/main/install.sh | bash
```

L’installateur sélectionne la dernière version stable, vérifie l’archive sélectionnée auprès du manifeste de la version et installe dans `~/.soulsteads/bin`. Consultez [vérification de la version et Homebrew](packaging/README.md#homebrew) pour les alternatives et l’utilisation hors ligne.

Relancez le même installateur pour mettre à jour une CLI vérifiée à l’emplacement standard. Les espaces de travail et sessions en cours sont conservés. Ajoutez `-s -- --version v0.3.0` après `bash` pour choisir une version précise. Utilisez `-s -- --replace` seulement si vous décidez de remplacer un fichier existant impossible à vérifier.

<a name="try-the-lifecycle-from-source"></a>

<a id="create-your-persistent-workspace"></a>
## Créer votre espace de travail persistant

Après avoir installé la CLI publiée, [configurez un espace de travail nommé](docs/workspace-guide.md#create-your-persistent-workspace) sur votre propre hôte Linux. Utilisez Podman ou Docker sans privilèges root, fournissez l’image dont votre agent a besoin et réutilisez cet espace de travail d’une session à l’autre. La version préliminaire facultative de KVM microVM nécessite un hôte Linux compatible et un système invité préparé par l’opérateur.

**Premier résultat:** après `init` et `start`, vérifiez que l’état de l’espace de travail est `running`. Enregistrez un fichier, arrêtez l’espace puis rouvrez-le pour vérifier que le fichier est toujours présent. L’état en cours d’exécution valide le cycle de vie de l’espace de travail, pas la disponibilité du navigateur.

<a id="guides"></a>
## Guides

- <a name="use-docker-instead"></a><a name="try-a-kvm-microvm"></a>[Configurer Docker](docs/workspace-guide.md#use-docker-instead) · [KVM microVM](docs/microvm.md)
- <a name="use-it-from-an-mcp-client"></a>[Connecter un client MCP](docs/workspace-guide.md#use-it-from-an-mcp-client)
- <a name="work-with-a-browser-inside-the-computer"></a><a name="watch-or-take-over-from-your-browser"></a>[Vérifier le navigateur hors ligne et préparer la visionneuse](docs/workspace-guide.md#work-with-a-browser-inside-the-computer)
- <a name="check-a-job-after-a-disconnect"></a><a name="bring-an-input-file-in-and-retrieve-a-saved-report"></a>[Récupérer une tâche après une déconnexion](docs/workspace-guide.md#check-a-job-after-a-disconnect) · [Importer des fichiers et récupérer les résultats](docs/workspace-guide.md#bring-an-input-file-in-and-retrieve-a-saved-report)
- [Feuille de route](ROADMAP.md) · [Empaquetage](packaging/README.md)

[Apache-2.0](LICENSE)

<!-- Soulsteads project concept and direction: Scott Glover (scottgl@gmail.com). -->
