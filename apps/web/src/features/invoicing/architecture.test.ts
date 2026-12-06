// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const feature = dirname(fileURLToPath(import.meta.url));
const source = resolve(feature, '../..');
// Generated service clients never import the app, so the walk skips them.
function files(path: string): string[] {
  return readdirSync(path, { withFileTypes: true }).flatMap((entry) => {
    if (entry.isDirectory()) {
      return entry.name === 'generated' || entry.name === 'node_modules'
        ? []
        : files(join(path, entry.name));
    }
    return /\.tsx?$/.test(entry.name) && !/\.test\./.test(entry.name)
      ? [join(path, entry.name)]
      : [];
  });
}
function importsIn(text: string) {
  return [...text.matchAll(/(?:from\s*|import\s*\()['"]([^'"]+)['"]/g)].map(
    (match) => match[1]
  );
}
function imports(file: string) {
  return importsIn(readFileSync(file, 'utf8'));
}
function featureTarget(file: string, path: string) {
  const absolute = path.startsWith('.')
    ? resolve(dirname(file), path)
    : path.startsWith('@app/')
      ? resolve(source, path.slice(5))
      : '';
  return absolute.startsWith(`${feature}/`)
    ? relative(feature, absolute)
    : undefined;
}

describe('Billing ownership boundaries', () => {
  it('keeps app consumers on explicit Billing entry points', async () => {
    const consumers = files(source).filter(
      (file) => !file.startsWith(`${feature}/`)
    );
    const texts = await Promise.all(
      consumers.map((file) => readFile(file, 'utf8'))
    );
    const leaks = consumers.flatMap((file, index) =>
      importsIn(texts[index]).flatMap((path) => {
        const target = featureTarget(file, path);
        return target &&
          /^(core|context|queries|primitives|components|views|tests)\//.test(
            target
          )
          ? [`${relative(source, file)} -> ${path}`]
          : [];
      })
    );
    expect(leaks).toEqual([]);
  }, 30_000);

  it('keeps core pure and the layers independent of production wiring', () => {
    const leaks = files(feature).flatMap((file) => {
      const layer = relative(feature, file).split('/')[0];
      return imports(file).flatMap((path) => {
        const target = featureTarget(file, path);
        const concrete =
          /^(?:@queries\/|@service-|@core\/context\/|@app\/lib\/analytics)/.test(
            path
          );
        const rootAdapter =
          target &&
          !target.includes('/') &&
          /adapter|^invoicing(?:-|$)/.test(target);
        const otherLayer = target?.split('/')[0];
        const invalid =
          layer === 'core'
            ? /^(?:solid-js|@queries\/|@service-|@core\/context\/)/.test(
                path
              ) ||
              (otherLayer && otherLayer !== 'core')
            : ['primitives', 'context'].includes(layer)
              ? concrete ||
                rootAdapter ||
                ['queries', 'views', 'components'].includes(otherLayer ?? '')
              : layer === 'views'
                ? concrete || rootAdapter || otherLayer === 'queries'
                : layer === 'components'
                  ? concrete ||
                    rootAdapter ||
                    ['queries', 'views', 'primitives'].includes(
                      otherLayer ?? ''
                    )
                  : false;
        return invalid ? [`${relative(feature, file)} -> ${path}`] : [];
      });
    });
    expect(leaks).toEqual([]);
  });

  it('keeps the in-memory api out of production code', () => {
    const leaks = files(feature).flatMap((file) =>
      relative(feature, file).startsWith('tests/')
        ? []
        : imports(file)
            .filter((path) => /(^|\/)tests\//.test(path))
            .map((path) => `${relative(feature, file)} -> ${path}`)
    );
    expect(leaks).toEqual([]);
  });
});
