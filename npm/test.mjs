// Installs the packed tool as a project would, and runs it from there.
import assert from "node:assert/strict";
import { execSync, spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout } from "node:timers/promises";

const root = resolve(import.meta.dirname, "..");
execSync("node npm/pack.mjs --local", { cwd: root, stdio: "ignore" });
const packed = readdirSync(join(root, "build", "npm"));
const file = packed.find((name) => name.startsWith("luau-svg-"));
assert(file && packed.some((name) => name.startsWith("rbxts-luau-svg-")), `packed only ${packed}`);

const project = mkdtempSync(join(tmpdir(), "luau-svg-"));
try {
	const tool = `file:${join(root, "build", "npm", file)}`;
	writeFileSync(join(project, "package.json"), JSON.stringify({ private: true, devDependencies: { "luau-svg": tool } }));
	execSync("npm install --offline --no-audit --no-fund --loglevel=error", { cwd: project, stdio: "inherit" });
	const run = (words) => spawnSync(`npx --no-install luau-svg ${words}`, { cwd: project, shell: true, encoding: "utf8" });

	assert.equal(run("--version").stdout.trim(), file.replace("luau-svg-", "luau-svg ").replace(".tgz", ""));
	assert.equal(run("nothing").status, 2);
	assert.equal(run("init").status, 0);
	const icons = join(project, "assets", "icons");
	mkdirSync(icons, { recursive: true });
	const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 2H10V10H2Z"/></svg>';
	writeFileSync(join(icons, "one.svg"), svg);
	assert.equal(run("--check").status, 1);

	const watching = spawn(process.execPath, [join("node_modules", "luau-svg", "bin", "luau-svg.js"), "--watch"], {
		cwd: project,
	});
	const module = join(project, "src", "shared", "icons.luau");
	for (let tries = 0; tries < 100 && !existsSync(module); tries++) {
		await setTimeout(100);
	}
	assert.match(readFileSync(module, "utf8"), /one/);
	watching.kill();
	await new Promise((resolve) => watching.on("exit", resolve));
	writeFileSync(join(icons, "two.svg"), svg);
	await setTimeout(1500);
	assert.doesNotMatch(readFileSync(module, "utf8"), /two/, "it still watches after it was stopped");
	console.log(`${file} works when it's installed`);
} finally {
	rmSync(project, { recursive: true, force: true, maxRetries: 5 });
}
