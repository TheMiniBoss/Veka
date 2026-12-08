---
title: macOS
summary: Fenêtres AppKit, rendu Metal, application Veka Editor.
order: 20
group: systems
status: available
---
Sur macOS, Veka ouvre des fenêtres AppKit et dessine avec Metal, en respectant l'écran Retina, le mode clair ou sombre et la couleur d'accentuation du système.

## Installer

Téléchargez `Veka-<version>-macOS.dmg` dans la page [Téléchargements](@/downloads/_index.md), puis glissez `VekaEditor.app` dans Applications. Tout est dans l'application : la commande `veka` et le SDK C sont dans `Contents/Resources`.

> [!NOTE]
> Les fichiers ne sont pas encore signés. Au premier lancement, faites un clic droit sur l'application puis « Ouvrir ».

## Construire soi-même

Il faut Rust et les outils en ligne de commande de Xcode. La suite est dans [Installer Veka](@/docs/start/install.md).
