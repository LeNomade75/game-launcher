# Exporter Playnite pour Game Launcher

Cet add-on ajoute une commande dans le menu **Extensions** de Playnite. Il exporte uniquement les entrées dont `IsCustomGame` vaut `true`. Les jeux importés par les plugins Steam, Epic, GOG, Xbox et autres ne sont pas inclus.

## Construire l'extension

La compilation doit être faite sous Windows, sur une machine où Playnite Desktop est installé.

1. Installer les outils de développement .NET Framework 4.6.2.
2. Ouvrir un terminal dans ce dossier.
3. Exécuter :

```powershell
dotnet build .\PlayniteGameLauncherExporter.csproj -c Release -p:PlayniteInstallDir="C:\Program Files\Playnite"
```

Adaptez `PlayniteInstallDir` si Playnite est installé ailleurs. Le dossier de sortie sera `bin\Release\net462`.

## Installer dans Playnite

1. Créer le dossier `%AppData%\Playnite\Extensions\GameLauncherCustomGamesExporter`.
2. Copier `extension.yaml` et `PlayniteGameLauncherExporter.dll` depuis le dossier de sortie dans ce dossier.
3. Redémarrer Playnite Desktop.

## Exporter puis importer

1. Dans Playnite Desktop, ouvrir **Extensions > Exporter les jeux personnalisés vers Game Launcher**.
2. Choisir l'emplacement du fichier JSON.
3. Dans Game Launcher, ouvrir **Paramètres > Jeux locaux > Importer depuis Playnite**.
4. Sélectionner le JSON exporté.

L'export inclut le nom, l'UUID Playnite stable, l'action de lancement principale, les arguments, les images (copiées à côté du JSON), le temps de jeu cumulé et la dernière activité. Game Launcher conserve l'identifiant Playnite pour reconnaître le même jeu sur plusieurs PC : ce temps cumulé est utilisé dans la catégorie Total uniquement et n'est pas additionné plusieurs fois dans la vue Tous les appareils. Les périodes datées restent basées sur les sessions Game Launcher. Game Launcher copie ensuite les images dans son propre dossier de données.

## Limites

- L'extension choisit la première action Playnite ayant un chemin de lancement. Les scripts pré/post-lancement Playnite ne sont pas exécutés par Game Launcher.
- La migration est conçue pour être effectuée une seule fois par installation Game Launcher.
- Les doublons sont reconnus par chemin d'exécutable ou nom normalisé. Les entrées correspondantes ne sont pas recréées ; les données manquantes d'un jeu personnalisé local peuvent être complétées.
