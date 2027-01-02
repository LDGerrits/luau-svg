# Fetching icons

`add` saves an `.svg` in the project, and that's all it does: the file is the project's own from then on, and a build needs no network. Rejected: naming icons in `luau-svg.toml` and fetching them when building. An icon that changes or goes on Iconify's side would then change or break a game.

Whose it is stands in the file, as a comment. A list beside the icons goes out of date as soon as one is renamed or deleted.

Curl does the fetching. macOS, Windows and nearly every Linux have it, with the proxy and the certificates of the machine. Rejected: an HTTP library in the tool, as its encryption needs a C compiler, and more, for each system that it's built for.
