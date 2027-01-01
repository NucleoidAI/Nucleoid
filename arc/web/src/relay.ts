import { spawn } from "node:child_process";

const [command, ...args] = process.argv.slice(2);

if (command === undefined) {
  console.log("No command to run");
  process.exit(2);
}

const child = spawn(command, args, {
  stdio: ["ignore", 1, 1],
  windowsHide: true,
});

child.on("error", (error: Error) => {
  console.log(`Could not start ${command}: ${error.message}`);
  process.exit(127);
});

child.on("exit", (code: number | null) => {
  process.exit(code ?? 1);
});
