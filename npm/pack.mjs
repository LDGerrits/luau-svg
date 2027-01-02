// Makes the two npm packages in build/npm, of a version that's released on GitHub: node npm/pack.mjs 1.0.0
// With --local the tool is the one in target/debug, for this machine only.
import { execFileSync, execSync } from "node:child_process";
import { chmodSync, copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const REPO = "LDGerrits/luau-svg";
const SYSTEMS = {
	"darwin-arm64": "macos-aarch64",
	"darwin-x64": "macos-x86_64",
	"linux-arm64": "linux-aarch64",
	"linux-x64": "linux-x86_64",
	"win32-arm64": "windows-aarch64",
	"win32-x64": "windows-x86_64",
};

const root = resolve(import.meta.dirname, "..");
const out = join(root, "build", "npm");
const isLocal = process.argv.includes("--local");
const { version } = JSON.parse(readFileSync(join(root, "runtime", "package.json"), "utf8"));
const wanted = process.argv[2];
if (!isLocal && wanted !== version) {
	throw new Error(`this is ${version}, and not ${wanted}: check out the tag of that version first`);
}

rmSync(out, { recursive: true, force: true });
const tool = join(out, "tool");
cpSync(join(root, "npm"), tool, { recursive: true });
copyFileSync(join(root, "LICENSE"), join(tool, "LICENSE"));
const about = JSON.parse(readFileSync(join(tool, "package.json"), "utf8"));
writeFileSync(join(tool, "package.json"), JSON.stringify({ ...about, version }, null, "\t"));

const here = `${process.platform}-${process.arch}`;
for (const [system, name] of Object.entries(SYSTEMS)) {
	const file = system.startsWith("win32") ? "luau-svg.exe" : "luau-svg";
	const folder = join(tool, "bin", system);
	if (isLocal) {
		if (system === here) {
			mkdirSync(folder);
			copyFileSync(join(root, "target", "debug", file), join(folder, file));
		}
		continue;
	}
	const zip = `luau-svg-${version}-${name}.zip`;
	execFileSync("gh", ["release", "download", `v${version}`, "--repo", REPO, "--pattern", zip, "--dir", out]);
	execFileSync("unzip", ["-q", join(out, zip), "-d", folder]);
	rmSync(join(out, zip));
	chmodSync(join(folder, file), 0o755);
}

for (const folder of [tool, join(root, "runtime")]) {
	execSync(`npm pack --silent --pack-destination "${out}"`, { cwd: folder, stdio: "inherit" });
}
rmSync(tool, { recursive: true });
