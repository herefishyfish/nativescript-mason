import * as nsCore from '@nativescript/core';
import { layout as coreLayout } from '@nativescript/core/utils';
import { configureMasonHost, makeMasonColor, pureArgbToHex, pureParseColor } from '@triniwiz/mason-core/host';
import { arrayBufferOf, masonEngine } from './panel-helpers';
import { encodeWindowsMask, WINDOWS_MASK_PROPERTIES } from './mask';

let configured = false;

/** Wires `@triniwiz/mason-core`'s host hooks to `@nativescript/core` and MasonKit platform helpers. */
export function ensureMasonCoreHost(): void {
  if (configured) return;
  configured = true;

  configureMasonHost({
    getDisplayDensity: () => coreLayout.getDisplayDensity(),
    getScreenScale: () => {
      const screen = (nsCore as any).Screen;
      const scale = screen?.mainScreen?.scale;
      return typeof scale === 'number' && scale > 0 ? scale : coreLayout.getDisplayDensity();
    },
    getAppFolder: () => (nsCore as any).knownFolders?.currentApp?.()?.path ?? '',
    joinPath: (...parts: string[]) => {
      const corePath = (nsCore as any).path;
      if (corePath && typeof corePath.join === 'function') {
        return corePath.join(...parts);
      }
      const cleaned = parts.filter((p) => p !== '');
      if (cleaned.length === 0) return '';
      const sep = cleaned[0].includes('\\') ? '\\' : '/';
      return cleaned
        .map((part, i) => (i === 0 ? part.replace(/[\\/]+$/, '') : part.replace(/^[\\/]+|[\\/]+$/g, '')))
        .filter(Boolean)
        .join(sep);
    },
    unsetValue: 'unsetValue' in nsCore ? (nsCore as any).unsetValue : Symbol.for('mason.unsetValue'),
    parseColor: (value: string) => {
      const CoreColor = (nsCore as any).Color;
      if (CoreColor && typeof CoreColor.isValid === 'function') {
        try {
          if (!CoreColor.isValid(value)) return null;
          const c = new CoreColor(value);
          return { r: c.r, g: c.g, b: c.b, a: c.a, argb: c.argb, hex: c.hex };
        } catch {
          return null;
        }
      }
      return pureParseColor(value);
    },
    createColor: (a: number, r: number, g: number, b: number) => {
      const CoreColor = (nsCore as any).Color;
      if (CoreColor && typeof CoreColor.isValid === 'function') {
        return new CoreColor(a, r, g, b);
      }
      return makeMasonColor(a, r, g, b);
    },
    argbToHex: (argb: number) => {
      const CoreColor = (nsCore as any).Color;
      if (CoreColor && typeof CoreColor.isValid === 'function') {
        return new CoreColor(argb).hex;
      }
      return pureArgbToHex(argb);
    },
    colorToRgba: (color: string) => {
      const CoreColor = (nsCore as any).Color;
      if (CoreColor && typeof CoreColor.isValid === 'function') {
        let color_: any;
        try {
          color_ = new CoreColor(/^color-mix\(/i.test(color) ? color : `color-mix(in srgb, ${color} 100%, transparent)`);
        } catch {
          return null;
        }
        if (color_.argb === -1) return null;
        return `rgba(${color_.r}, ${color_.g}, ${color_.b}, ${+(color_.a / 255).toFixed(4)})`;
      }
      const parsed = pureParseColor(color);
      return parsed ? `rgba(${parsed.r}, ${parsed.g}, ${parsed.b}, ${+(parsed.a / 255).toFixed(4)})` : null;
    },
    getMasonEngine: masonEngine,
    arrayBufferOf,
    encodeWindowsMask,
    windowsMaskProperties: WINDOWS_MASK_PROPERTIES,
  });
}

ensureMasonCoreHost();
