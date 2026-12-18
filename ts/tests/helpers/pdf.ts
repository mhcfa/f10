import { inflateSync } from "node:zlib";

type PdfValue =
  | { readonly kind: "null" }
  | { readonly kind: "bool"; readonly value: boolean }
  | { readonly kind: "number"; readonly value: number }
  | { readonly kind: "name"; readonly value: string }
  | { readonly kind: "string"; readonly bytes: Uint8Array }
  | { readonly kind: "ref"; readonly obj: number; readonly gen: number }
  | { readonly kind: "array"; readonly items: readonly PdfValue[] }
  | { readonly kind: "dict"; readonly entries: ReadonlyMap<string, PdfValue> }
  | {
      readonly kind: "stream";
      readonly dict: ReadonlyMap<string, PdfValue>;
      readonly data: Uint8Array;
    };

interface CodespaceRange {
  readonly byteLen: number;
  readonly start: number;
  readonly end: number;
}

interface ToUnicodeCMap {
  readonly codespaceRanges: readonly CodespaceRange[];
  readonly mappings: ReadonlyMap<number, ReadonlyMap<number, string>>;
  readonly defaultByteLen: number;
}

type FontDecoder = (bytes: Uint8Array) => string;

function isPdfWhitespace(byte: number): boolean {
  return (
    byte === 0x00 ||
    byte === 0x09 ||
    byte === 0x0a ||
    byte === 0x0c ||
    byte === 0x0d ||
    byte === 0x20
  );
}

function isPdfDelimiter(byte: number): boolean {
  return (
    byte === 0x28 || // (
    byte === 0x29 || // )
    byte === 0x3c || // <
    byte === 0x3e || // >
    byte === 0x5b || // [
    byte === 0x5d || // ]
    byte === 0x7b || // {
    byte === 0x7d || // }
    byte === 0x2f || // /
    byte === 0x25 // %
  );
}

function hexNibble(byte: number): number {
  if (byte >= 0x30 && byte <= 0x39) {
    return byte - 0x30;
  }
  if (byte >= 0x41 && byte <= 0x46) {
    return byte - 0x41 + 10;
  }
  if (byte >= 0x61 && byte <= 0x66) {
    return byte - 0x61 + 10;
  }
  return -1;
}

function bytesToLatin1(bytes: Uint8Array): string {
  let out = "";
  for (const byte of bytes) {
    out += String.fromCharCode(byte);
  }
  return out;
}

function decodeUtf16BeBytes(bytes: Uint8Array): string {
  if (bytes.byteLength === 0) {
    return "";
  }
  if (bytes.byteLength === 1) {
    return String.fromCharCode(bytes[0] ?? 0);
  }
  const units: number[] = [];
  for (let i = 0; i + 1 < bytes.byteLength; i += 2) {
    const hi = bytes[i] ?? 0;
    const lo = bytes[i + 1] ?? 0;
    units.push((hi << 8) | lo);
  }
  return String.fromCharCode(...units);
}

function decodeHexToBytes(hex: string): Uint8Array {
  const digits: number[] = [];
  for (let i = 0; i < hex.length; i += 1) {
    const code = hex.charCodeAt(i);
    if (isPdfWhitespace(code)) {
      continue;
    }
    const nibble = hexNibble(code);
    if (nibble < 0) {
      throw new Error(`invalid PDF hex digit in "${hex}"`);
    }
    digits.push(nibble);
  }
  if (digits.length % 2 === 1) {
    digits.push(0);
  }
  const out = new Uint8Array(digits.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    out[i] = ((digits[i * 2] ?? 0) << 4) | (digits[i * 2 + 1] ?? 0);
  }
  return out;
}

function bytesToUintBe(bytes: Uint8Array): number {
  let value = 0;
  for (const byte of bytes) {
    value = value * 256 + byte;
  }
  return value;
}

function readLiteralString(
  bytes: Uint8Array,
  start: number,
): { readonly bytes: Uint8Array; readonly next: number } {
  const out: number[] = [];
  let pos = start + 1; // skip opening '('
  let depth = 1;
  while (pos < bytes.byteLength && depth > 0) {
    const ch = bytes[pos] ?? 0;
    if (ch === 0x5c) {
      // backslash escape
      pos += 1;
      if (pos >= bytes.byteLength) {
        break;
      }
      const esc = bytes[pos] ?? 0;
      if (esc === 0x6e) {
        out.push(0x0a); // \n
        pos += 1;
      } else if (esc === 0x72) {
        out.push(0x0d); // \r
        pos += 1;
      } else if (esc === 0x74) {
        out.push(0x09); // \t
        pos += 1;
      } else if (esc === 0x62) {
        out.push(0x08); // \b
        pos += 1;
      } else if (esc === 0x66) {
        out.push(0x0c); // \f
        pos += 1;
      } else if (esc === 0x28 || esc === 0x29 || esc === 0x5c) {
        out.push(esc);
        pos += 1;
      } else if (esc === 0x0d) {
        // line continuation \<CR> or \<CR><LF>
        pos += 1;
        if (bytes[pos] === 0x0a) {
          pos += 1;
        }
      } else if (esc === 0x0a) {
        // line continuation \<LF>
        pos += 1;
      } else if (esc >= 0x30 && esc <= 0x37) {
        // 1..3 octal digits
        let octal = esc - 0x30;
        pos += 1;
        for (let k = 0; k < 2 && pos < bytes.byteLength; k += 1) {
          const d = bytes[pos] ?? 0;
          if (d >= 0x30 && d <= 0x37) {
            octal = (octal << 3) + (d - 0x30);
            pos += 1;
          } else {
            break;
          }
        }
        out.push(octal & 0xff);
      } else {
        // PDF spec: ignore backslash before any other character
        out.push(esc);
        pos += 1;
      }
    } else if (ch === 0x28) {
      depth += 1;
      out.push(ch);
      pos += 1;
    } else if (ch === 0x29) {
      depth -= 1;
      if (depth > 0) {
        out.push(ch);
      }
      pos += 1;
    } else if (ch === 0x0d) {
      // PDF spec normalizes unescaped CR and CRLF inside literal strings to LF
      out.push(0x0a);
      pos += 1;
      if (bytes[pos] === 0x0a) {
        pos += 1;
      }
    } else {
      out.push(ch);
      pos += 1;
    }
  }
  return { bytes: new Uint8Array(out), next: pos };
}

function readHexString(
  bytes: Uint8Array,
  start: number,
): { readonly bytes: Uint8Array; readonly next: number } {
  const digits: number[] = [];
  let pos = start + 1; // skip '<'
  while (pos < bytes.byteLength) {
    const ch = bytes[pos] ?? 0;
    pos += 1;
    if (ch === 0x3e) {
      break;
    }
    if (isPdfWhitespace(ch)) {
      continue;
    }
    const nibble = hexNibble(ch);
    if (nibble < 0) {
      throw new Error(`invalid PDF hex string byte 0x${ch.toString(16)} at offset ${pos - 1}`);
    }
    digits.push(nibble);
  }
  if (digits.length % 2 === 1) {
    digits.push(0);
  }
  const out = new Uint8Array(digits.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    out[i] = ((digits[i * 2] ?? 0) << 4) | (digits[i * 2 + 1] ?? 0);
  }
  return { bytes: out, next: pos };
}

function readName(
  bytes: Uint8Array,
  start: number,
): { readonly name: string; readonly next: number } {
  const out: number[] = [];
  let pos = start + 1; // skip '/'
  while (pos < bytes.byteLength) {
    const ch = bytes[pos] ?? 0;
    if (isPdfWhitespace(ch) || isPdfDelimiter(ch)) {
      break;
    }
    if (ch === 0x23 && pos + 2 < bytes.byteLength) {
      const hi = hexNibble(bytes[pos + 1] ?? 0);
      const lo = hexNibble(bytes[pos + 2] ?? 0);
      if (hi >= 0 && lo >= 0) {
        out.push((hi << 4) | lo);
        pos += 3;
        continue;
      }
    }
    out.push(ch);
    pos += 1;
  }
  return { name: bytesToLatin1(new Uint8Array(out)), next: pos };
}

class ByteScanner {
  readonly bytes: Uint8Array;
  pos: number;

  constructor(bytes: Uint8Array, start = 0) {
    this.bytes = bytes;
    this.pos = start;
  }

  skipTrivia(): void {
    while (this.pos < this.bytes.byteLength) {
      const ch = this.bytes[this.pos] ?? 0;
      if (isPdfWhitespace(ch)) {
        this.pos += 1;
        continue;
      }
      if (ch === 0x25) {
        // '%' comment until EOL
        this.pos += 1;
        while (this.pos < this.bytes.byteLength) {
          const c = this.bytes[this.pos] ?? 0;
          this.pos += 1;
          if (c === 0x0a || c === 0x0d) {
            break;
          }
        }
        continue;
      }
      break;
    }
  }

  peekByte(): number | undefined {
    return this.bytes[this.pos];
  }

  readKeyword(): string {
    this.skipTrivia();
    const start = this.pos;
    while (this.pos < this.bytes.byteLength) {
      const ch = this.bytes[this.pos] ?? 0;
      if (isPdfWhitespace(ch) || isPdfDelimiter(ch)) {
        break;
      }
      this.pos += 1;
    }
    return bytesToLatin1(this.bytes.subarray(start, this.pos));
  }

  parseValue(): PdfValue {
    this.skipTrivia();
    if (this.pos >= this.bytes.byteLength) {
      throw new Error(`unexpected EOF parsing PDF value at offset ${this.pos}`);
    }
    const ch = this.bytes[this.pos] ?? 0;

    // Dict << ... >> or hex string < ... >
    if (ch === 0x3c) {
      if (this.bytes[this.pos + 1] === 0x3c) {
        return this.parseDict();
      }
      const hex = readHexString(this.bytes, this.pos);
      this.pos = hex.next;
      return { kind: "string", bytes: hex.bytes };
    }

    // Literal string (...)
    if (ch === 0x28) {
      const lit = readLiteralString(this.bytes, this.pos);
      this.pos = lit.next;
      return { kind: "string", bytes: lit.bytes };
    }

    // Name /...
    if (ch === 0x2f) {
      const parsed = readName(this.bytes, this.pos);
      this.pos = parsed.next;
      return { kind: "name", value: parsed.name };
    }

    // Array [...]
    if (ch === 0x5b) {
      return this.parseArray();
    }

    // Keyword, boolean, null, number, or indirect reference (`N G R`)
    const tokenStart = this.pos;
    const kw = this.readKeyword();
    if (kw === "null") {
      return { kind: "null" };
    }
    if (kw === "true") {
      return { kind: "bool", value: true };
    }
    if (kw === "false") {
      return { kind: "bool", value: false };
    }
    if (/^[+-]?(?:\d+\.?\d*|\.\d+)$/.test(kw)) {
      const num = Number(kw);
      // Look ahead for `N G R` indirect reference when first token is a non-negative integer
      if (/^\d+$/.test(kw)) {
        const savedPos = this.pos;
        const second = this.readKeyword();
        if (/^\d+$/.test(second)) {
          const third = this.readKeyword();
          if (third === "R") {
            return { kind: "ref", obj: num, gen: Number(second) };
          }
        }
        this.pos = savedPos;
      }
      return { kind: "number", value: num };
    }
    throw new Error(`unexpected PDF token "${kw}" at offset ${tokenStart}`);
  }

  private parseArray(): PdfValue {
    this.pos += 1; // skip '['
    const items: PdfValue[] = [];
    while (true) {
      this.skipTrivia();
      if (this.pos >= this.bytes.byteLength) {
        throw new Error("unterminated PDF array");
      }
      if (this.bytes[this.pos] === 0x5d) {
        this.pos += 1;
        return { kind: "array", items };
      }
      items.push(this.parseValue());
    }
  }

  private parseDict(): PdfValue {
    this.pos += 2; // skip '<<'
    const entries = new Map<string, PdfValue>();
    while (true) {
      this.skipTrivia();
      if (this.pos >= this.bytes.byteLength) {
        throw new Error("unterminated PDF dictionary");
      }
      if (this.bytes[this.pos] === 0x3e && this.bytes[this.pos + 1] === 0x3e) {
        this.pos += 2;
        return { kind: "dict", entries };
      }
      const keyVal = this.parseValue();
      if (keyVal.kind !== "name") {
        throw new Error(`expected PDF dictionary key name, got ${keyVal.kind}`);
      }
      const value = this.parseValue();
      entries.set(keyVal.value, value);
    }
  }
}

class PdfDocumentParser {
  private readonly bytes: Uint8Array;
  private readonly xrefOffsets = new Map<number, number>();
  private readonly cache = new Map<number, PdfValue>();
  readonly trailer: ReadonlyMap<string, PdfValue>;

  constructor(bytes: Uint8Array) {
    this.bytes = bytes;
    const startXrefOffset = this.findStartXref();
    this.trailer = this.loadXrefChain(startXrefOffset);
  }

  private findStartXref(): number {
    const tailLen = Math.min(this.bytes.byteLength, 2048);
    const tail = bytesToLatin1(this.bytes.subarray(this.bytes.byteLength - tailLen));
    const matches = [...tail.matchAll(/startxref\s+(\d+)/g)];
    const last = matches.at(-1);
    if (last?.[1] === undefined) {
      throw new Error("invalid PDF: missing startxref offset");
    }
    return Number(last[1]);
  }

  private loadXrefChain(initialOffset: number): ReadonlyMap<string, PdfValue> {
    let firstTrailer: ReadonlyMap<string, PdfValue> | undefined;
    let offset: number | undefined = initialOffset;
    const visited = new Set<number>();

    while (offset !== undefined) {
      if (visited.has(offset)) {
        throw new Error(`invalid PDF: cyclic xref /Prev offset ${offset}`);
      }
      visited.add(offset);

      const scanner: ByteScanner = new ByteScanner(this.bytes, offset);
      const kw = scanner.readKeyword();
      if (kw !== "xref") {
        throw new Error(`invalid PDF: expected "xref" table at offset ${offset}, got "${kw}"`);
      }

      while (true) {
        const nextKw = scanner.readKeyword();
        if (nextKw === "trailer") {
          break;
        }
        if (!/^\d+$/.test(nextKw)) {
          throw new Error(`invalid PDF xref subsection start "${nextKw}"`);
        }
        const firstObj = Number(nextKw);
        const countStr = scanner.readKeyword();
        if (!/^\d+$/.test(countStr)) {
          throw new Error(`invalid PDF xref subsection count "${countStr}"`);
        }
        const count = Number(countStr);
        for (let i = 0; i < count; i += 1) {
          const entryOffsetStr = scanner.readKeyword();
          const genStr = scanner.readKeyword();
          const flag = scanner.readKeyword();
          if (flag === "n") {
            const objNum = firstObj + i;
            if (!this.xrefOffsets.has(objNum)) {
              this.xrefOffsets.set(objNum, Number(entryOffsetStr));
            }
          } else if (flag !== "f") {
            throw new Error(`invalid PDF xref flag "${flag}" (gen ${genStr})`);
          }
        }
      }

      const trailerVal: PdfValue = scanner.parseValue();
      if (trailerVal.kind !== "dict") {
        throw new Error("invalid PDF: trailer is not a dictionary");
      }
      if (firstTrailer === undefined) {
        firstTrailer = trailerVal.entries;
      }

      const prev: PdfValue | undefined = trailerVal.entries.get("Prev");
      offset = prev?.kind === "number" ? prev.value : undefined;
    }

    if (firstTrailer === undefined) {
      throw new Error("invalid PDF: missing trailer");
    }
    return firstTrailer;
  }

  resolve(value: PdfValue | undefined): PdfValue | undefined {
    if (value?.kind === "ref") {
      return this.readObject(value.obj);
    }
    return value;
  }

  readObject(objNum: number): PdfValue {
    const cached = this.cache.get(objNum);
    if (cached !== undefined) {
      return cached;
    }
    const offset = this.xrefOffsets.get(objNum);
    if (offset === undefined) {
      throw new Error(`PDF xref missing object ${objNum}`);
    }
    const scanner = new ByteScanner(this.bytes, offset);
    const idStr = scanner.readKeyword();
    const genStr = scanner.readKeyword();
    const objKw = scanner.readKeyword();
    if (Number(idStr) !== objNum || !/^\d+$/.test(genStr) || objKw !== "obj") {
      throw new Error(
        `invalid PDF indirect object header at offset ${offset} for object ${objNum}`,
      );
    }

    const value = scanner.parseValue();
    const savedPos = scanner.pos;
    const maybeStream = scanner.readKeyword();
    if (value.kind === "dict" && maybeStream === "stream") {
      // Advance past single EOL after `stream` (`\r\n` or `\n`)
      let dataStart = scanner.pos;
      if (this.bytes[dataStart] === 0x0d && this.bytes[dataStart + 1] === 0x0a) {
        dataStart += 2;
      } else if (this.bytes[dataStart] === 0x0a || this.bytes[dataStart] === 0x0d) {
        dataStart += 1;
      }
      const lengthVal = this.resolve(value.entries.get("Length"));
      if (
        lengthVal?.kind !== "number" ||
        !Number.isInteger(lengthVal.value) ||
        lengthVal.value < 0
      ) {
        throw new Error(`PDF stream object ${objNum} missing valid /Length`);
      }
      const dataEnd = dataStart + lengthVal.value;
      if (dataEnd > this.bytes.byteLength) {
        throw new Error(`PDF stream object ${objNum} /Length exceeds file bounds`);
      }
      const streamObj: PdfValue = {
        kind: "stream",
        dict: value.entries,
        data: this.bytes.subarray(dataStart, dataEnd),
      };
      this.cache.set(objNum, streamObj);
      return streamObj;
    }

    scanner.pos = savedPos;
    this.cache.set(objNum, value);
    return value;
  }

  decodeStream(stream: Extract<PdfValue, { readonly kind: "stream" }>): Uint8Array {
    const filterVal = this.resolve(stream.dict.get("Filter"));
    if (filterVal === undefined || filterVal.kind === "null") {
      return stream.data;
    }
    const filters: string[] = [];
    if (filterVal.kind === "name") {
      filters.push(filterVal.value);
    } else if (filterVal.kind === "array") {
      for (const item of filterVal.items) {
        const resolved = this.resolve(item);
        if (resolved?.kind !== "name") {
          throw new Error("invalid PDF /Filter array item");
        }
        filters.push(resolved.value);
      }
    } else {
      throw new Error(`unsupported PDF /Filter value kind "${filterVal.kind}"`);
    }

    let current: Uint8Array = stream.data;
    for (const filter of filters) {
      if (filter === "FlateDecode") {
        const inflated = inflateSync(current);
        current = new Uint8Array(inflated.buffer, inflated.byteOffset, inflated.byteLength);
      } else {
        throw new Error(`unsupported PDF stream filter "/${filter}"`);
      }
    }
    return current;
  }

  collectPages(): readonly {
    readonly pageDict: ReadonlyMap<string, PdfValue>;
    readonly inheritedResources?: ReadonlyMap<string, PdfValue>;
  }[] {
    const root = this.resolve(this.trailer.get("Root"));
    if (root?.kind !== "dict") {
      throw new Error("invalid PDF: /Root catalog is not a dictionary");
    }
    const pagesRoot = this.resolve(root.entries.get("Pages"));
    if (pagesRoot?.kind !== "dict") {
      throw new Error("invalid PDF: /Pages root is not a dictionary");
    }

    const pages: {
      readonly pageDict: ReadonlyMap<string, PdfValue>;
      readonly inheritedResources?: ReadonlyMap<string, PdfValue>;
    }[] = [];

    const visit = (
      nodeDict: ReadonlyMap<string, PdfValue>,
      inheritedResources?: ReadonlyMap<string, PdfValue>,
    ): void => {
      const ownResVal = this.resolve(nodeDict.get("Resources"));
      const activeResources = ownResVal?.kind === "dict" ? ownResVal.entries : inheritedResources;
      const typeVal = this.resolve(nodeDict.get("Type"));
      const nodeType = typeVal?.kind === "name" ? typeVal.value : undefined;

      if (nodeType === "Page") {
        pages.push({
          pageDict: nodeDict,
          ...(activeResources !== undefined ? { inheritedResources: activeResources } : {}),
        });
        return;
      }

      const kidsVal = this.resolve(nodeDict.get("Kids"));
      if (kidsVal?.kind !== "array") {
        throw new Error("invalid PDF: /Pages node missing /Kids array");
      }
      for (const kidRef of kidsVal.items) {
        const kid = this.resolve(kidRef);
        if (kid?.kind !== "dict") {
          throw new Error("invalid PDF: /Kids entry did not resolve to a dictionary");
        }
        visit(kid.entries, activeResources);
      }
    };

    visit(pagesRoot.entries);
    return pages;
  }
}

function parseToUnicodeCMap(cmapBytes: Uint8Array): ToUnicodeCMap {
  const source = bytesToLatin1(cmapBytes);
  const codespaceRanges: CodespaceRange[] = [];
  const mappings = new Map<number, Map<number, string>>();

  const putMapping = (byteLen: number, code: number, decoded: string): void => {
    let bucket = mappings.get(byteLen);
    if (bucket === undefined) {
      bucket = new Map<number, string>();
      mappings.set(byteLen, bucket);
    }
    bucket.set(code, decoded);
  };

  for (const block of source.matchAll(/begincodespacerange\b([\s\S]*?)\bendcodespacerange/g)) {
    const body = block[1] ?? "";
    const hexMatches = [...body.matchAll(/<([0-9A-Fa-f\s]+)>/g)];
    for (let i = 0; i + 1 < hexMatches.length; i += 2) {
      const startBytes = decodeHexToBytes(hexMatches[i]?.[1] ?? "");
      const endBytes = decodeHexToBytes(hexMatches[i + 1]?.[1] ?? "");
      if (startBytes.byteLength > 0 && startBytes.byteLength === endBytes.byteLength) {
        codespaceRanges.push({
          byteLen: startBytes.byteLength,
          start: bytesToUintBe(startBytes),
          end: bytesToUintBe(endBytes),
        });
      }
    }
  }

  for (const block of source.matchAll(/beginbfchar\b([\s\S]*?)\bendbfchar/g)) {
    const body = block[1] ?? "";
    const hexMatches = [...body.matchAll(/<([0-9A-Fa-f\s]+)>/g)];
    for (let i = 0; i + 1 < hexMatches.length; i += 2) {
      const srcBytes = decodeHexToBytes(hexMatches[i]?.[1] ?? "");
      const dstBytes = decodeHexToBytes(hexMatches[i + 1]?.[1] ?? "");
      if (srcBytes.byteLength > 0) {
        putMapping(srcBytes.byteLength, bytesToUintBe(srcBytes), decodeUtf16BeBytes(dstBytes));
      }
    }
  }

  for (const block of source.matchAll(/beginbfrange\b([\s\S]*?)\bendbfrange/g)) {
    const body = block[1] ?? "";
    const rangePattern =
      /<([0-9A-Fa-f\s]+)>\s*<([0-9A-Fa-f\s]+)>\s*(?:<([0-9A-Fa-f\s]+)>|\[([\s\S]*?)\])/g;
    for (const match of body.matchAll(rangePattern)) {
      const startBytes = decodeHexToBytes(match[1] ?? "");
      const endBytes = decodeHexToBytes(match[2] ?? "");
      const byteLen = startBytes.byteLength;
      if (byteLen === 0 || endBytes.byteLength !== byteLen) {
        continue;
      }
      const startCode = bytesToUintBe(startBytes);
      const endCode = bytesToUintBe(endBytes);
      if (match[3] !== undefined) {
        const dstStartBytes = decodeHexToBytes(match[3]);
        const baseUnits: number[] = [];
        for (let i = 0; i + 1 < dstStartBytes.byteLength; i += 2) {
          baseUnits.push(((dstStartBytes[i] ?? 0) << 8) | (dstStartBytes[i + 1] ?? 0));
        }
        if (baseUnits.length === 0 && dstStartBytes.byteLength === 1) {
          baseUnits.push(dstStartBytes[0] ?? 0);
        }
        const lastIdx = baseUnits.length - 1;
        for (let code = startCode; code <= endCode; code += 1) {
          const offset = code - startCode;
          const units = [...baseUnits];
          if (lastIdx >= 0) {
            units[lastIdx] = ((units[lastIdx] ?? 0) + offset) & 0xffff;
          }
          putMapping(byteLen, code, String.fromCharCode(...units));
        }
      } else if (match[4] !== undefined) {
        const arrMatches = [...match[4].matchAll(/<([0-9A-Fa-f\s]+)>/g)];
        for (let i = 0; i < arrMatches.length && startCode + i <= endCode; i += 1) {
          const dstBytes = decodeHexToBytes(arrMatches[i]?.[1] ?? "");
          putMapping(byteLen, startCode + i, decodeUtf16BeBytes(dstBytes));
        }
      }
    }
  }

  const defaultByteLen =
    codespaceRanges[0]?.byteLen ?? [...mappings.keys()].toSorted((a, b) => a - b)[0] ?? 1;
  return { codespaceRanges, mappings, defaultByteLen };
}

function makeCMapDecoder(cmap: ToUnicodeCMap): FontDecoder {
  const candidateLengths = [
    ...new Set([
      ...cmap.codespaceRanges.map((range) => range.byteLen),
      ...cmap.mappings.keys(),
      cmap.defaultByteLen,
    ]),
  ].toSorted((a, b) => a - b);

  return (bytes: Uint8Array): string => {
    let out = "";
    let pos = 0;
    while (pos < bytes.byteLength) {
      let matched = false;
      for (const byteLen of candidateLengths) {
        if (pos + byteLen > bytes.byteLength) {
          continue;
        }
        const code = bytesToUintBe(bytes.subarray(pos, pos + byteLen));
        const inRange =
          cmap.codespaceRanges.length === 0 ||
          cmap.codespaceRanges.some(
            (range) => range.byteLen === byteLen && code >= range.start && code <= range.end,
          );
        if (!inRange) {
          continue;
        }
        const mapped = cmap.mappings.get(byteLen)?.get(code);
        if (mapped !== undefined) {
          out += mapped;
          pos += byteLen;
          matched = true;
          break;
        }
      }
      if (!matched) {
        pos += Math.min(cmap.defaultByteLen, bytes.byteLength - pos);
      }
    }
    return out;
  };
}

function buildFontDecoders(
  pdf: PdfDocumentParser,
  resources: ReadonlyMap<string, PdfValue> | undefined,
): ReadonlyMap<string, FontDecoder> {
  const decoders = new Map<string, FontDecoder>();
  if (resources === undefined) {
    return decoders;
  }
  const fontDictVal = pdf.resolve(resources.get("Font"));
  if (fontDictVal?.kind !== "dict") {
    return decoders;
  }
  for (const [fontName, fontRef] of fontDictVal.entries) {
    const fontObj = pdf.resolve(fontRef);
    if (fontObj?.kind !== "dict") {
      continue;
    }
    const toUnicodeObj = pdf.resolve(fontObj.entries.get("ToUnicode"));
    if (toUnicodeObj?.kind === "stream") {
      const cmapBytes = pdf.decodeStream(toUnicodeObj);
      decoders.set(fontName, makeCMapDecoder(parseToUnicodeCMap(cmapBytes)));
    } else {
      decoders.set(fontName, bytesToLatin1);
    }
  }
  return decoders;
}

type ContentToken =
  | { readonly kind: "operand"; readonly value: PdfValue }
  | { readonly kind: "operator"; readonly name: string };

function tokenizeContentStream(bytes: Uint8Array): readonly ContentToken[] {
  const scanner = new ByteScanner(bytes, 0);
  const tokens: ContentToken[] = [];

  while (true) {
    scanner.skipTrivia();
    const ch = scanner.peekByte();
    if (ch === undefined) {
      break;
    }
    if (ch === 0x28 || ch === 0x3c || ch === 0x2f || ch === 0x5b) {
      tokens.push({ kind: "operand", value: scanner.parseValue() });
      continue;
    }
    const kw = scanner.readKeyword();
    if (kw === "") {
      break;
    }
    if (kw === "true") {
      tokens.push({ kind: "operand", value: { kind: "bool", value: true } });
    } else if (kw === "false") {
      tokens.push({ kind: "operand", value: { kind: "bool", value: false } });
    } else if (kw === "null") {
      tokens.push({ kind: "operand", value: { kind: "null" } });
    } else if (/^[+-]?(?:\d+\.?\d*|\.\d+)$/.test(kw)) {
      tokens.push({ kind: "operand", value: { kind: "number", value: Number(kw) } });
    } else {
      tokens.push({ kind: "operator", name: kw });
    }
  }
  return tokens;
}

function extractStreamText(
  pdf: PdfDocumentParser,
  contentBytes: Uint8Array,
  resources: ReadonlyMap<string, PdfValue> | undefined,
  visitedForms: Set<number>,
): string {
  const fontDecoders = buildFontDecoders(pdf, resources);
  const tokens = tokenizeContentStream(contentBytes);
  const operands: PdfValue[] = [];
  const chunks: string[] = [];

  let currentFont: string | undefined;
  let currentY = 0;
  let lastEmittedY: number | null = null;

  const decodeStringBytes = (bytes: Uint8Array): string => {
    const decoder = currentFont !== undefined ? fontDecoders.get(currentFont) : undefined;
    return decoder !== undefined ? decoder(bytes) : bytesToLatin1(bytes);
  };

  const emitChunk = (text: string, forceNewline = false): void => {
    if (text.length === 0) {
      return;
    }
    if (forceNewline || (lastEmittedY !== null && Math.abs(currentY - lastEmittedY) > 1.0)) {
      chunks.push("\n");
    }
    chunks.push(text);
    lastEmittedY = currentY;
  };

  for (const token of tokens) {
    if (token.kind === "operand") {
      operands.push(token.value);
      continue;
    }

    switch (token.name) {
      case "BT": {
        currentY = 0;
        break;
      }
      case "Tf": {
        const fontOperand = operands.at(-2);
        if (fontOperand?.kind === "name") {
          currentFont = fontOperand.value;
        }
        break;
      }
      case "Tm": {
        const fOperand = operands.at(-1);
        if (fOperand?.kind === "number") {
          currentY = fOperand.value;
        }
        break;
      }
      case "Td":
      case "TD": {
        const tyOperand = operands.at(-1);
        if (tyOperand?.kind === "number") {
          currentY += tyOperand.value;
        }
        break;
      }
      case "Tj": {
        const strOperand = operands.at(-1);
        if (strOperand?.kind === "string") {
          emitChunk(decodeStringBytes(strOperand.bytes));
        }
        break;
      }
      case "TJ": {
        const arrOperand = operands.at(-1);
        if (arrOperand?.kind === "array") {
          let combined = "";
          for (const item of arrOperand.items) {
            if (item.kind === "string") {
              combined += decodeStringBytes(item.bytes);
            }
          }
          emitChunk(combined);
        }
        break;
      }
      case "'":
      case '"': {
        const strOperand = operands.at(-1);
        if (strOperand?.kind === "string") {
          emitChunk(decodeStringBytes(strOperand.bytes), true);
        }
        break;
      }
      case "Do": {
        const nameOperand = operands.at(-1);
        if (nameOperand?.kind === "name" && resources !== undefined) {
          const xObjDict = pdf.resolve(resources.get("XObject"));
          if (xObjDict?.kind === "dict") {
            const xObjEntry = xObjDict.entries.get(nameOperand.value);
            const formObjNum = xObjEntry?.kind === "ref" ? xObjEntry.obj : undefined;
            if (formObjNum === undefined || !visitedForms.has(formObjNum)) {
              const xObj = pdf.resolve(xObjEntry);
              if (xObj?.kind === "stream") {
                const subtype = pdf.resolve(xObj.dict.get("Subtype"));
                if (subtype?.kind === "name" && subtype.value === "Form") {
                  if (formObjNum !== undefined) {
                    visitedForms.add(formObjNum);
                  }
                  const formResVal = pdf.resolve(xObj.dict.get("Resources"));
                  const formResources =
                    formResVal?.kind === "dict" ? formResVal.entries : resources;
                  const nestedText = extractStreamText(
                    pdf,
                    pdf.decodeStream(xObj),
                    formResources,
                    visitedForms,
                  );
                  if (nestedText.length > 0) {
                    emitChunk(nestedText, chunks.length > 0);
                  }
                }
              }
            }
          }
        }
        break;
      }
      default: {
        break;
      }
    }
    operands.length = 0;
  }

  return chunks.join("");
}

/**
 * Hermetically extracts selectable Unicode text from a 1-based PDF page without external binaries.
 * Resolves `/Catalog` -> `/Pages` -> `/Kids`, inflates `/Contents` streams, parses each font's
 * `/ToUnicode` CMap (`beginbfchar` / `beginbfrange`), and decodes `Tf`/`Tj`/`TJ`/`'`/`"` runs.
 */
export function extractPdfPageText(pdfBytes: Uint8Array, pageNumber: number): string {
  if (!Number.isInteger(pageNumber) || pageNumber < 1) {
    throw new Error(`pageNumber must be a 1-based positive integer, got ${pageNumber}`);
  }
  const pdf = new PdfDocumentParser(pdfBytes);
  const pages = pdf.collectPages();
  const entry = pages[pageNumber - 1];
  if (entry === undefined) {
    throw new Error(`PDF has ${pages.length} page(s); requested page ${pageNumber}`);
  }

  const contentsVal = pdf.resolve(entry.pageDict.get("Contents"));
  if (contentsVal === undefined || contentsVal.kind === "null") {
    return "";
  }

  const streams: Uint8Array[] = [];
  if (contentsVal.kind === "stream") {
    streams.push(pdf.decodeStream(contentsVal));
  } else if (contentsVal.kind === "array") {
    for (const item of contentsVal.items) {
      const resolved = pdf.resolve(item);
      if (resolved?.kind === "stream") {
        streams.push(pdf.decodeStream(resolved));
      }
    }
  } else {
    throw new Error(`unexpected PDF page /Contents kind "${contentsVal.kind}"`);
  }

  const totalLen = streams.reduce((acc, s) => acc + s.byteLength + 1, 0);
  const merged = new Uint8Array(totalLen);
  let offset = 0;
  for (const s of streams) {
    merged.set(s, offset);
    offset += s.byteLength;
    merged[offset] = 0x0a;
    offset += 1;
  }

  return extractStreamText(pdf, merged, entry.inheritedResources, new Set());
}
