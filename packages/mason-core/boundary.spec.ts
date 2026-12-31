import { describe, expect, it } from 'vitest';
import { readdirSync, readFileSync } from 'node:fs';
import { extname, join, relative } from 'node:path';

const CORE_ROOT = __dirname;
const CODE_EXTENSIONS = new Set(['.ts', '.js', '.mjs', '.cjs']);

function walkFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name === 'node_modules' || entry.name === 'dist') continue;
      out.push(...walkFiles(full));
    } else if (CODE_EXTENSIONS.has(extname(entry.name))) {
      out.push(full);
    }
  }
  return out;
}

describe('@triniwiz/mason-core zero-legacy-core boundary', () => {
  it('has zero imports or requires of @nativescript/core in every .ts/.js file', () => {
    const files = walkFiles(CORE_ROOT).filter((file) => !file.endsWith('boundary.spec.ts'));
    expect(files.length).toBeGreaterThan(20);

    const violations: string[] = [];
    const forbidden = /(?:from\s+['"]@nativescript\/core(?:\/|['"])|require\(\s*['"]@nativescript\/core(?:\/|['"])|import\(\s*['"]@nativescript\/core(?:\/|['"]))/;

    for (const file of files) {
      const content = readFileSync(file, 'utf8');
      const lines = content.split(/\r?\n/);
      lines.forEach((line, idx) => {
        if (forbidden.test(line)) {
          violations.push(`${relative(CORE_ROOT, file)}:${idx + 1}: ${line.trim()}`);
        }
      });
    }

    expect(violations).toEqual([]);
  });

  it('declares zero @nativescript/core dependency in package.json', () => {
    const pkg = JSON.parse(readFileSync(join(CORE_ROOT, 'package.json'), 'utf8'));
    expect(pkg.name).toBe('@triniwiz/mason-core');
    expect(pkg.dependencies?.['@nativescript/core']).toBeUndefined();
    expect(pkg.peerDependencies?.['@nativescript/core']).toBeUndefined();
  });
});
