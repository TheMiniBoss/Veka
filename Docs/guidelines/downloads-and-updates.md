# Downloads and updates

### VG-DOWNLOAD-01 (should) Identify the release before asking someone to download it.

Show the version, channel, date and important changes. Lead with the stable release when available. Put the changelog of the release below its download actions, collapsed by default, with a segmented picker for the kinds of change it contains (Added, Changed, Removed, Known issues) and no segment for an empty kind. If the only build is a preview, label it clearly and explain who should try it. Keep release notes and checksums close to the file.

Let people change the selected operating system to prepare an installation on another computer. Show architecture, file name, size and package type beside the action. A picker changes the selection. “Download Windows installer” starts the transfer.

### VG-DOWNLOAD-02 (must) Keep the selected system and file when a transfer fails.

If the release list cannot load, keep a direct link to the releases page available. If a file is unavailable for the selected architecture, offer other compatible options. On a network failure, offer Retry with the same selection. A failed transfer must never appear as an installable file.

### VG-DOWNLOAD-03 (should) Keep installed versions side by side and say which one a project uses.

When an app installs versions of a tool, as Veka installs Veka Editor, show the version each project opens with and let people choose another one. When that version was removed, say so in the project's row and open it with the newest one.

### VG-DOWNLOAD-04 (must) Never let a failed or removed version break what works.

Unpack a new version apart and list it only once it is complete. When a download fails, keep the other versions usable and offer Retry. Removing a version asks first, with Cancel, and says what happens to the projects that use it.

### VG-DOWNLOAD-05 (should) Install what an app needs on first launch, and leave removals alone.

When an app cannot work without a download, start it on first launch, show its progress and what it is, and offer Retry. When people need different parts, as in Veka, download nothing until they choose: one screen that offers the usual part and says what works without it, with a second button of the same size to go on without it. Remember that choice, and keep the parts in the settings. Once it is installed, go straight to the first useful thing, such as naming a project. Do not download again what someone removed on purpose.

### VG-DOWNLOAD-06 (should) Let people install only the part they need.

List the parts of a release apart, such as an editor, a command line tool and an SDK, each with what it is for, its size and its own Install, progress and Retry. A part that needs another brings it along, without being asked twice. For a part that is either there or not, a switch says both what is installed and how to change it: turning it off asks first. When the part can't be had, say why instead of showing a switch that does nothing. When a part needs no download, say how to use it and let people copy the line. Updating or splitting an app keeps the parts people already had.

### VG-LIBRARY-01 (must) Ask before installing something that runs native code.

A plugin runs with all the rights of the person. Name it, say that it runs code on their computer, and let them cancel. Content that only describes views, such as a Veka add-on, installs without this question; its permissions are asked when it is added to a project.

### VG-LIBRARY-02 (must) Never install from a link alone.

A link from a website opens the package's page in the app, with its name, author and kind. The person chooses Install there.

### VG-LIBRARY-03 (should) Keep showing what comes with the app.

A package that ships with the app stays in its library, so people who look for it find it. Say that it comes with the app, how to turn it on, and offer no Install.

### VG-LIBRARY-04 (should) Install tools in the app, and add content to a project.

A plugin extends the app: its action is **Install**, once for every compatible version of the app, and each project turns it on or off with a switch. An add-on is content: its action is **Add to project…**, which asks for the project and copies the add-on there, so the project keeps working on another computer. Say which versions of the app a plugin works with, and refuse the others before the download.

### VG-LIBRARY-05 (should) Sort packages by category, the same everywhere.

List the categories beside the packages, or in a menu when the window is narrow, and show only those that hold something. A list that fits in a screen or two needs no column of categories, as in Veka: one list, a search that also finds the name of a category, and the category on the page of the package. Use the same names and order in the app, its editor and its website. The kind of a package, such as add-on or plugin, is a detail of its row, not a category.

### VG-UPDATE-01 (must) Give people time to save before restarting.

Explain whether the update requires closing the app. Offer a way to defer the restart. Check for unsaved work before closing windows, then make the installed version easy to find after relaunch. If installation fails, identify the version still in use and the next available action.
