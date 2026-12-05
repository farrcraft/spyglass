# Game data

spyglass needs the game's world generation data for each game version you use. It keeps that data in a **bundle**: a folder it builds on your machine from the game's own server jar. spyglass ships nothing of Mojang's, so it downloads the jar from Mojang (about 60 MB, once per version) and builds the bundle from it. Building takes about half a minute, plus the download the first time.

You need one bundle for each game version you want to explore.

## From the viewer

Start `spyglass-viewer`. If you have no bundles yet, it welcomes you with one step, **Get a game version**:

1. The newest release is picked; pick another from the list if you like. The card says how big the download is, whether the Java it needs was found, and where the data will be saved (**Change** picks another place: next to spyglass, in your user folder, or somewhere else).
2. Press **Get 26.3** (or whichever version you picked).

The viewer with no game data yet:

![The welcome card: Get a game version, with 26.3 as the latest release picked, Get 26.3, Java 25 found, Saved in bundles with Change, a second step Explore a seed, and a link to choose a folder of game data you already have](images/viewer-welcome.png)

The card then lists each step as it finishes: finding Java, downloading the server, running the game's data generator and saving. **Cancel** stops at any point and keeps nothing. When it's done, the map opens with villages marked, and a note says you choose what's marked in **Layers**.

Getting 26.3, while the game's data generator runs:

![The card while getting 26.3: a progress bar, Found Java 25 and Downloaded Minecraft's 26.3 server checked, Running the game's data generator in progress, Saving it in bundles still to come, Cancel at the top, and three things to try when it's ready](images/viewer-getting.png)

If Java wasn't found, **Get** stays off and the card says where to get the right version; press **Look again** once it's installed. If you already have bundles from `spyglass-extract`, press **Choose its folder** instead.

### Settings › Game versions

To add another version later, open **Settings** (the gear in the top bar) at **Game versions**, or choose **Get another version…** under the world switcher's game version. **Get another version** at the top picks one, newest first: each says whether it's a release or a snapshot, whether this build of spyglass was checked against it, or that it's already on this computer. For one not checked, the **i** beside **Get it** says what that means. Press **Get it**.

Below, **On this computer** lists the versions you have, each with Release, Pre-release or Snapshot and **Checked** or **Not checked** (hover it for what that means). A version being fetched is listed first, with its progress and **Stop**. Closing Settings doesn't stop it: the status bar keeps its progress and Stop.

Settings at **Game versions**, with eight versions in the repository's `bundles` folder and 26.4-rc-1, which this build wasn't checked against, picked to get:

![Settings at Game versions: Get another version with 26.4-rc-1 picked, its option saying pre-release, not checked, then Get it and an i that says what that means; below, On this computer, eight versions with their kind, Checked and Remove, and the folder with Change](images/viewer-settings-versions.png)

**Remove** deletes a version's folder after asking. If it's the version on the map, the map moves to another; getting it back means downloading it again.

The folder they're kept in is shown above the list. **Change…** picks another (next to spyglass, your user folder, or somewhere else), and **Look for game versions again** picks up folders you added or removed yourself.

## From a terminal

```sh
spyglass-extract 26.3
```

Run it once for each version you want. On its own, `spyglass-extract` gets the latest release, and `spyglass-extract latest-snapshot` gets the latest snapshot. To check a bundle hasn't been damaged, run `spyglass-extract verify <folder>`.

| Option              | Default                    | What it does                                          |
| ------------------- | -------------------------- | ----------------------------------------------------- |
| `--out <dir>`       | the bundles folder         | Where bundles go, each in its own `<version>` folder. |
| `--force`           | off                        | Replace an existing bundle.                           |
| `--java <path>`     | search                     | A Java home or executable to try first.               |
| `--cache-dir <dir>` | your per-user cache folder | Where downloaded server jars are kept.                |

## Java

Building a bundle runs the game's own data generator, so it needs Java, in the version the game itself needs: Java 25 for 26.3. If you've played that game version, you probably have it already, because the launcher installs it. spyglass looks for Java in:

- `JAVA_HOME`;
- your `PATH`;
- the usual install folders;
- the runtimes the official Minecraft Launcher and the Modrinth App install.

If it finds none, the error lists every place it looked. Install Java, for example [Eclipse Temurin](https://adoptium.net), or tell the extractor where it is with `--java <path>`.

Only building bundles needs Java. Nothing else in spyglass does.

## Where bundles go

Every spyglass program looks for bundles in the first of these that exists:

1. the folder named in the `SPYGLASS_BUNDLES` environment variable;
2. a `bundles` folder in the folder you run the program from;
3. a `bundles` folder next to the programs;
4. your per-user data folder:

| System  | Folder                                           |
| ------- | ------------------------------------------------ |
| Windows | `%LOCALAPPDATA%\spyglass\data\bundles`           |
| macOS   | `~/Library/Application Support/spyglass/bundles` |
| Linux   | `~/.local/share/spyglass/bundles`                |

The extractor saves bundles there too, unless you give `--out`. Every command's `--help` shows which folder it's using, and `--bundles <dir>` picks another folder for one command.

## Which game versions

```sh
spyglass --version
```

This lists the game versions this build of spyglass was checked against the real game for. A bundle for any other version still works, but spyglass warns that its answers may differ from the game's. A newer spyglass may support that version.

If you have several bundles, the `spyglass` command uses the newest release unless you pick one with `--game-version <id>`. It uses a snapshot only when you name it. With `--world`, it uses your world's own version. The viewer opens the version you used last, and you can switch with **Game version** in the world switcher.
