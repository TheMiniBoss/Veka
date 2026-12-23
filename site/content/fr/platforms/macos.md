---
title: macOS
summary: Fenêtres AppKit, rendu Metal, application Veka Editor.
order: 20
group: systems
status: available
---
Sur macOS, Veka ouvre des fenêtres AppKit et dessine avec Metal, en respectant l'écran Retina, le mode clair ou sombre et la couleur d'accentuation du système.

## Installer

Téléchargez `Veka-<version>-macOS.dmg` dans la page [Téléchargements](@/downloads/_index.md), puis glissez `Veka.app` dans Applications. Dans la page **Installations** de Veka, installez Veka Editor, la commande `veka` seule ou le SDK C et C++ : ils vont sous `~/Library/Application Support/Veka` (la commande dans `bin`, le SDK dans `SDK/current`).

> [!NOTE]
> Consultez [les étapes d'ouverture](@/docs/troubleshooting/unsigned-files.md) si le système affiche un avertissement de signature.

## Construire soi-même

Il faut Rust et les outils en ligne de commande de Xcode. La suite est dans [Installer Veka](@/docs/start/install.md).
