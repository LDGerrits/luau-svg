# The packages

The tool and the runtime are apart: one runs on a computer, the other in the game, and a Luau project can do without npm. Rokit only installs programs, so a Luau project gets the runtime from Wally. Rejected: a tool that writes the runtime into the project, so that Rokit would be enough. Everyone would then have our files in their own repository, and a newer tool would change them there.

The tool is one npm package with the build for every system in it, about 11 MB. Rejected: a package for each system, of which npm installs the right one. That saves a download of some 9 MB, for seven packages to publish instead of one, and the tool is missing where a project skips optional packages. Also rejected: fetching the build when it's installed, as pnpm doesn't run the scripts of a package unless it's told to.

The npm packages are made of what's released on GitHub, so they hold the same files as what Rokit installs.
