# Node-LibXML

A fast, memory-safe Node.js native **NAPI-RS** addon written in **100% pure Rust** (powered by [xmloxide] and [uppsala]) for well-formedness checks, DTD/XSD validation, DOCTYPE inspection, and XPath evaluation.

## Version Compatibility

| Package Version | Node.js Versions | Supported Platforms | Notes |
| --- | --- | --- | --- |
| **`6.1.x`** (latest) | **Node 18+ (N-API v4+)** | **Linux, macOS & Windows (`x64`, `arm64`)** | **100% pure Rust** via NAPI-RS, `xmloxide`, and `uppsala`. **Windows support restored!** |
| **`5.x`** (`npm i node-libxml@5`) | Node 10 – 24 | Linux, macOS & Windows (64-bit, ARM >= Node 16) | Last C++ version with Windows support. |
| **`3.2.5`** (`npm i node-libxml@3.2.5`) | Node 4, 6, 8 (legacy LTS) | Linux, macOS & Windows | Pre-N-API legacy release. |

> [!NOTE]
> **Version 6.1.0+** is rewritten in pure Rust using **NAPI-RS**, **[xmloxide]** (XML 1.0 parser, DTD validation, XPath 1.0), and **[uppsala]** (XSD schema validation). There are no C/C++ files or `libxml2` system dependencies, and **Windows (`x64` & `arm64`) is supported again**.

---

## Features

- Well-formedness check with detailed error reporting
- XML validation against **DTD** and **XSD (Schema)**
- DOCTYPE metadata extraction (`name`, `externalId`, `systemId`)
- XPath 1.0 evaluation (`boolean`, `number`, `string`, node sets, etc.)
- Load XML from a file path or a string
- 100% pure Rust — zero C/C++ build dependencies (`node-gyp` is no longer required)

## Requirements

- Prebuilt native binaries distributed via npm platform packages (`optionalDependencies`) — no Rust toolchain needed for end users.
- **64-bit** (`x64` / `arm64`) on **Linux**, **macOS**, and **Windows**.

## Why `node-libxml`?

Unlike [libxmljs], `node-libxml` is designed for high-throughput validation workflows:

- **DTD & XSD validation**: Validate XML documents against DTDs and XSD schemas.
- **Non-throwing well-formedness checks**: Well-formedness errors are captured in `libxml.wellformedErrors` instead of throwing uncaught exceptions.
- **Parallel-friendly**: Works cleanly in parallel worker/forked processes.
- **Flexible input**: Load XML from a file path or directly from a string.
- **Faster batch validation**: Load a DTD or XSD schema into memory **once** and validate multiple XML documents against it without reloading the schema each time.
- **Memory-safe**: Pure Rust implementation with zero `unsafe` FFI bindings.

---

## Installation

```bash
npm install node-libxml
```

---

## Quick Start

```javascript
const { Libxml } = require("node-libxml");
// or: import { Libxml } from "node-libxml";

const libxml = new Libxml();

// 1. Check well-formedness (from file or string)
const xmlIsWellformed = libxml.loadXml("path/to/xml");
const xmlIsWellformedStr = libxml.loadXmlFromString("<name>test</name>");

console.log(xmlIsWellformed);
console.log(libxml.wellformedErrors);

// 2. Inspect DOCTYPE
console.log(libxml.getDtd());

// 3. Validate against DTD(s)
libxml.loadDtds(["path/to/dtd1", "path/to/dtd2"]);
const xmlIsValid = libxml.validateAgainstDtds();
console.log(xmlIsValid);
console.log(libxml.validationDtdErrors);

// 4. Evaluate XPath expressions
const aRandomPathBoolean = libxml.xpathSelect("boolean(//some/path)");
const aRandomPathNumber = libxml.xpathSelect("number(//some/path)");
const countSomeElements = libxml.xpathSelect("count(//some/path)");
```

See [tests/libxml-test.spec.ts](tests/libxml-test.spec.ts) for more usage examples.

---

## API Reference

### Loading

#### `loadXml(path: string): boolean`
Loads and parses an XML file from disk.
- **Returns:** `true` if well-formed, `false` otherwise.
- **Side effect:** Populates `libxml.wellformedErrors` (array) when errors occur.

#### `loadXmlFromString(xml: string): boolean`
Loads and parses an XML document from a string.
- **Returns:** `true` if well-formed, `false` otherwise.
- **Side effect:** Populates `libxml.wellformedErrors` (array) when errors occur.

#### `loadDtds(paths: string[]): void`
Loads one or more DTD files into memory.
- **Side effect:** Populates `libxml.dtdsLoadedErrors` (array) if any DTD fails to load.

#### `loadSchemas(paths: string[]): void`
Loads one or more XSD schema files into memory ([example](tests/libxml-test.spec.ts#L206)).
- **Side effect:** Populates `libxml.schemasLoadedErrors` (array) if any schema fails to load.

---

### Validation

#### `validateAgainstDtds(maxErrorNumber?: number): string | boolean | null`
Validates the loaded XML against the previously loaded DTD(s).
- **Returns:**
  - `string` — path/name of the first DTD that validated the document
  - `false` — if no loaded DTD validated the document
  - `null` — if no DTDs were successfully loaded
- **Side effect:** Populates `libxml.validationDtdErrors` when validation fails.

#### `validateAgainstSchemas(maxErrorNumber?: number): string | boolean | null`
Validates the loaded XML against the previously loaded XSD schema(s).
- **Returns:**
  - `string` — path/name of the first schema that validated the document
  - `false` — if no loaded schema validated the document
  - `null` — if no schemas were successfully loaded
- **Side effect:** Populates `libxml.validationSchemaErrors` when validation fails.

---

### Inspection & XPath

#### `getDtd(): { name: string; externalId: string; systemId: string } | null`
Returns the DOCTYPE metadata (`name`, `externalId`, `systemId`) of the currently loaded XML document.

#### `xpathSelect(xpath: string): any`
Evaluates an XPath expression on the currently loaded XML document ([example](tests/libxml-test.spec.ts#L109)).
- **Returns:** The evaluated value (`boolean`, `number`, `string`, etc.), or `null` if there is no match.

---

### Memory Management

Call these methods once you are finished processing documents or before overwriting loaded resources ([example](tests/libxml-test.spec.ts#L138)).

#### `freeXml(): void`
Frees the loaded XML document from memory and clears `wellformedErrors`.

#### `freeDtds(): void`
Frees all loaded DTDs from memory and clears `dtdsLoadedErrors` and `validationDtdErrors`.

#### `freeSchemas(): void`
Frees all loaded XSD schemas from memory and clears `schemasLoadedErrors` and `validationSchemaErrors`.

#### `clearAll(): void`
Frees all loaded XML, DTDs, and XSD schemas from memory.

---

## Building & Publishing (NAPI-RS)

### Local Build

```bash
npm install
npm run build
npm run compile
npm test
```

### Cross-Compilation

Add the desired Rust targets with `rustup target add <triple>` (and install `cargo-zigbuild` / `cargo-xwin` when cross-compiling across OSes):

```bash
npm run build-mac-x64
npm run build-mac-arm64
npm run build-linux-x64
npm run build-linux-arm64
npm run build-windows-x64
npm run build-windows-arm64
```

### Publishing to npm

This package uses NAPI-RS per-platform `optionalDependencies` (`npm/<target>/`) so end users download only the prebuilt binary for their OS/architecture:

1. Build binaries for all targets (locally via `--cross-compile` or via the included GitHub Actions workflow `.github/workflows/release.yml`).
2. Collect `.node` artifacts into `artifacts/` and copy them into `npm/*`:
   ```bash
   npm run artifacts
   ```
3. Publish the platform packages and main package:
   ```bash
   npm run prepublish
   ```

[xmloxide]: https://crates.io/crates/xmloxide
[uppsala]: https://crates.io/crates/uppsala
[libxmljs]: https://github.com/libxmljs/libxmljs
