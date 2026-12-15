# start | Getting started
1C Studio puts running 1C infobases, downloading releases, converting sources, reading infobases without 1C and checking code in one window. Anything that changes files asks first; infobases are opened read-only.
## The window
- The menu on the left: a click on the 1C Studio mark folds it to icons and back. The state is remembered.
- «Settings» is at the bottom of the menu: the settings of every section are there, the code editor of «Read infobase» included.
- The «Theme» button at the bottom of the menu: catalog style, dark or light, Minimal mode.
## Language
- Russian, English and Uzbek (new Latin: ö, ğ, ş, ç). Switch it in «Settings» → «Language»; the choice is saved.
## Command line
- `1C_Studio <file>` opens a .1CD, .cf, .cfe, .epf, .erf or a folder of sources in «Read infobase».
- `--section bases|releases|convert|reader|check|guide|settings` opens a section.

# bases | Infobases
The list of infobases, as in the 1C launcher: the same ibases.v8i, the same groups and launch parameters.
## Launching
- «1C:Enterprise» — the client set for the infobase (a double click does the same).
- «Thin client» — always 1cv8c. If the chosen platform has none, you get a message; the thick client is not started instead.
- «Designer» — DESIGNER mode.
- «1C:EDT» — opens the newest 1C:EDT found with this infobase's workspace. The first time, pick a workspace from the known ones or set a folder; it is remembered and the cross forgets it.
## Other
- «Open in Read infobase» — tables and code of a file infobase without 1C.
- «New infobase» adds an existing one or creates an empty file infobase.
- «Remove from the list» does not touch the infobase files.

# releases | Download
Releases from releases.1c.ru: platform, 1C:EDT, configurations. The catalog comes from the cache; the site is asked only on a button.
## The catalog tree
- Kind → family → product → versions. A click on a product unfolds its versions; a click on a version shows its files on the right.
- Searching unfolds the whole tree; the button next to the search folds it.
- «Versions from the site» under a product refreshes its versions.
## Files of a version
- Tick files and press «Download»: it resumes from where it stopped (.part) and can be cancelled.
- A configuration can be «Installed into templates» — 1cv8.efd unpacked into the 1C templates folder.
- Sign in with «Sign in»; the password is kept only if «remember» is ticked.

# convert | Conversion
Turns 1C sources from one form into another without 1C and without 1C:EDT (our own converter, edtconv).
## Choosing the direction
- At the top, «From»: cards of formats (.cf, .cfe, .epf, .erf, XML dump, EDT project).
- Below, «Into»: only the directions the converter can do. Directions still in development are marked «soon».
- The bar on top shows the choice: [from] → [into].
## Running
- Set the source file or folder and the result folder, press «Convert». The work runs in the background; the window does not freeze.

# reader | Read infobase
Viewing 1C without 1C, read-only: file infobases .1CD, and also .cf, .cfe, .epf, .erf, XML dumps (Configuration.xml) and 1C:EDT projects.
## What can be opened
- «Open file…» — .1CD, .cf, .cfe, .epf, .erf. Containers are first unpacked to XML (into the user's cache); the file itself is not changed.
- «Open folder…» — an XML dump or an EDT project. Sources have no tables: the code opens right away.
## Configuration code
- A tree as in the Designer: every object, roles, subsystems, common attributes and scheduled jobs included; each class has its own mark.
- Subsystem filter: the list above the tree, or a click on a subsystem in the tree. What the subsystem and those under it hold is shown.
- A click on a module opens it and shows its regions and methods; the arrow folds them. A method folded in the tree is folded in the text too. «Fold all procedures and functions» and «Unfold all» are above the text.
## Checking
- Code is checked with our rules (bsl-check, the same as edtconv check), without Java or an external BSL LS.
- After «Magic», «Align» and fixes the check runs again, and line numbers of the remarks are updated.
- Modules with `//@strict-types` get their descriptions checked: types of parameters and of the returned value.

# check | Code check
Checks .bsl files and whole projects with the rules of edtconv check: errors and warnings, an HTML report.
## How to check
- Set a file, an XML dump folder or an EDT project and press «Check». The time it will take is estimated first.
- Remarks are grouped by rule; a click opens the file at the line.
## Rules
- Your own rules live in the project's .edtconv/rules (JSON) and are picked up automatically.
- Strict typing (`//@strict-types`): method descriptions and parameter types are checked; inferring the types of expressions, as EDT does, is not done yet.

# settings | Settings
Every setting of the application in one place; changes apply at once and are saved.
## Parts of the settings
- «Language» — Russian, English, Uzbek.
- «Appearance» — theme, dark or light.
- «Launching 1C» — user, 1C window mode, bundled libraries for 1C on Linux.
- «Infobases and platforms» — the infobase list file and platform folders.
- «Code editor (Read infobase)» — font, line length, automatic check.
- «Releases», «Portable mode», «About».
