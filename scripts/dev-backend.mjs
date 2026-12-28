import { spawn, execFileSync } from 'node:child_process';
import path from 'node:path';
import process from 'node:process';

const root = process.cwd();
const isWin = process.platform === 'win32';
const bin = path.join(root, 'target', 'debug', isWin ? 'open-chatui.exe' : 'open-chatui');

function killProjectBinary() {
    if (!isWin) {
        try {
            execFileSync('pkill', ['-f', bin], { stdio: 'ignore' });
        } catch {
            // no matching process
        }
        return;
    }

    const rootEscaped = root.replace(/'/g, "''");
    const ps = `
$root = '${rootEscaped}'
Get-CimInstance Win32_Process -Filter "Name = 'open-chatui.exe'" |
  Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($root, [System.StringComparison]::OrdinalIgnoreCase) } |
  ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
`;
    try {
        execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', ps], { stdio: 'ignore' });
    } catch {
        // no matching process
    }
}

function run(command, args, { inherit = true } = {}) {
    return spawn(command, args, {
        cwd: root,
        stdio: inherit ? 'inherit' : 'ignore',
        shell: isWin,
        windowsHide: true,
    });
}

killProjectBinary();

const build = run('cargo', ['build']);
build.on('exit', (code) => {
    if (code !== 0) {
        process.exit(code ?? 1);
    }

    const children = [run(bin, []), run(bin, ['queue:work'])];

    const shutdown = () => {
        for (const child of children) {
            if (!child.killed) {
                child.kill(isWin ? undefined : 'SIGTERM');
            }
        }
        killProjectBinary();
    };

    process.on('SIGINT', () => {
        shutdown();
        process.exit(0);
    });
    process.on('SIGTERM', () => {
        shutdown();
        process.exit(0);
    });
    process.on('exit', shutdown);

    for (const child of children) {
        child.on('exit', (childCode) => {
            shutdown();
            process.exit(childCode ?? 1);
        });
    }
});
