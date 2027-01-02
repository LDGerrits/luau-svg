#!/usr/bin/env node
const { spawn } = require("node:child_process");
const { join } = require("node:path");

const name = process.platform === "win32" ? "luau-svg.exe" : "luau-svg";
const tool = spawn(join(__dirname, `${process.platform}-${process.arch}`, name), process.argv.slice(2), {
	stdio: "inherit",
});
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
	process.on(signal, () => tool.kill(signal));
}
tool.on("error", (error) => {
	console.error(error.message);
	process.exit(2);
});
tool.on("exit", (code, signal) => {
	if (signal) {
		process.removeAllListeners(signal);
		process.kill(process.pid, signal);
	} else {
		process.exit(code);
	}
});
