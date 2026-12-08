// Prints the directory of the docs that ship with the installed rich-text-laravel crate.
// Managed by rich-text-laravel: run `laravel rich-text:skills` to update it.
import { execFileSync } from 'node:child_process';
import path from 'node:path';

const rustc = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
const host = rustc.match(/^host:\s*(\S+)/m)?.[1];

if (!host) {
    console.error('could not determine rustc host target');
    process.exit(1);
}

const args = ['metadata', '--format-version', '1', '--filter-platform', host];
const execOptions = { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 };

let raw;

try {
    raw = execFileSync('cargo', [...args, '--offline'], {
        ...execOptions,
        stdio: ['ignore', 'pipe', 'ignore'],
    });
} catch {
    try {
        raw = execFileSync('cargo', args, execOptions);
    } catch (error) {
        process.exit(error.status ?? 1);
    }
}

const meta = JSON.parse(raw);
const pkg = meta.packages.find((entry) => entry.name === 'rich-text-laravel');

if (!pkg) {
    console.error('rich-text-laravel package not found in cargo metadata');
    process.exit(1);
}

console.log(path.join(path.dirname(pkg.manifest_path), 'docs'));
