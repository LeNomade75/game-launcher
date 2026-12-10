using Microsoft.Win32;
using Playnite.SDK;
using Playnite.SDK.Models;
using Playnite.SDK.Plugins;
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Web.Script.Serialization;

namespace GameLauncher.PlayniteExporter
{
    public class PlayniteGameLauncherExporter : GenericPlugin
    {
        public override Guid Id { get; } = Guid.Parse("7f4e3b2a-9d8c-4a6b-bf51-2c3d4e5f6071");

        public PlayniteGameLauncherExporter(IPlayniteAPI api) : base(api)
        {
            Properties = new GenericPluginProperties { HasSettings = false };
        }

        public override IEnumerable<MainMenuItem> GetMainMenuItems(GetMainMenuItemsArgs args)
        {
            yield return new MainMenuItem
            {
                Description = "Exporter les jeux personnalisés vers Game Launcher",
                MenuSection = "@",
                Action = _ => ExportCustomGames()
            };
        }

        private void ExportCustomGames()
        {
            var dialog = new SaveFileDialog
            {
                Title = "Exporter les jeux personnalisés pour Game Launcher",
                Filter = "Export Game Launcher (*.json)|*.json",
                FileName = "game-launcher-playnite-export.json",
                AddExtension = true,
                DefaultExt = ".json"
            };

            if (dialog.ShowDialog() != true) return;

            var outputDirectory = Path.GetDirectoryName(dialog.FileName);
            var mediaDirectory = Path.Combine(outputDirectory, "game-launcher-playnite-media");
            Directory.CreateDirectory(mediaDirectory);

            var exported = new List<ExportGame>();
            foreach (var game in PlayniteApi.Database.Games.Where(g => g.IsCustomGame))
            {
                var action = GetLaunchAction(game);
                var executable = action == null ? null : ReadString(action, "Path");
                if (string.IsNullOrWhiteSpace(executable)) continue;

                executable = executable.Trim().Trim('"');
                var workingDirectory = ReadString(action, "WorkingDir");
                if (!Path.IsPathRooted(executable))
                {
                    var baseDirectory = !string.IsNullOrWhiteSpace(workingDirectory)
                        ? workingDirectory
                        : game.InstallDirectory;
                    if (!string.IsNullOrWhiteSpace(baseDirectory))
                    {
                        executable = Path.GetFullPath(Path.Combine(baseDirectory, executable));
                    }
                }

                exported.Add(new ExportGame
                {
                    id = game.Id.ToString(),
                    name = game.Name ?? "Jeu sans nom",
                    isCustomGame = true,
                    executablePath = executable,
                    arguments = ReadString(action, "Arguments"),
                    workingDirectory = workingDirectory,
                    playtimeSeconds = game.Playtime,
                    lastActivity = game.LastActivity.HasValue
                        ? game.LastActivity.Value.ToUniversalTime().ToString("o")
                        : null,
                    coverPath = CopyMedia(game.CoverImage, game.Id.ToString("N") + "_cover", mediaDirectory),
                    backgroundPath = CopyMedia(game.BackgroundImage, game.Id.ToString("N") + "_background", mediaDirectory)
                });
            }

            var payload = new ExportPayload { schemaVersion = 1, source = "playnite", games = exported };
            var serializer = new JavaScriptSerializer { MaxJsonLength = int.MaxValue };
            File.WriteAllText(dialog.FileName, serializer.Serialize(payload));

            PlayniteApi.Dialogs.ShowMessage(
                exported.Count + " jeu(x) personnalisé(s) exporté(s).\n\n" +
                "Dans Game Launcher, ouvrez Paramètres > Jeux locaux > Importer depuis Playnite " +
                "et sélectionnez le fichier JSON créé."
            );
        }

        private static object GetLaunchAction(Game game)
        {
            var property = game.GetType().GetProperty("GameActions", BindingFlags.Public | BindingFlags.Instance);
            var actions = property == null ? null : property.GetValue(game, null) as IEnumerable;
            if (actions == null) return null;

            foreach (var action in actions)
            {
                if (!string.IsNullOrWhiteSpace(ReadString(action, "Path"))) return action;
            }
            return null;
        }

        private static string ReadString(object instance, string propertyName)
        {
            if (instance == null) return null;
            var property = instance.GetType().GetProperty(propertyName, BindingFlags.Public | BindingFlags.Instance);
            return property == null ? null : property.GetValue(instance, null) as string;
        }

        private string CopyMedia(string databaseReference, string fileStem, string mediaDirectory)
        {
            if (string.IsNullOrWhiteSpace(databaseReference)) return null;

            string source = null;
            try { source = PlayniteApi.Database.GetFullFilePath(databaseReference); }
            catch { if (File.Exists(databaseReference)) source = databaseReference; }

            if (string.IsNullOrWhiteSpace(source) || !File.Exists(source)) return null;
            var targetName = fileStem + Path.GetExtension(source);
            File.Copy(source, Path.Combine(mediaDirectory, targetName), true);
            return Path.Combine("game-launcher-playnite-media", targetName);
        }

        private sealed class ExportPayload
        {
            public int schemaVersion { get; set; }
            public string source { get; set; }
            public List<ExportGame> games { get; set; }
        }

        private sealed class ExportGame
        {
            public string id { get; set; }
            public string name { get; set; }
            public bool isCustomGame { get; set; }
            public string executablePath { get; set; }
            public string arguments { get; set; }
            public string workingDirectory { get; set; }
            public string coverPath { get; set; }
            public string backgroundPath { get; set; }
            public ulong playtimeSeconds { get; set; }
            public string lastActivity { get; set; }
        }
    }
}
