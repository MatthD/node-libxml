# Node-LibXML

A fast, zero-dependency Node.js native N-API wrapper around [libxml2] for well-formedness checks, DTD/XSD validation, DOCTYPE inspection, and XPath evaluation.

## Version Compatibility

| Package Version | Node.js Versions | Supported Platforms | Notes |
| --- | --- | --- | --- |
| **`6.x`** (latest) | **Node v26** (and N-API) | **Linux & macOS (64-bit: `x64`, `arm64`)** | **Not compatible with Windows.** |
| **`5.x`** (`npm i node-libxml@5`) | Node 10 – 24 | Linux, macOS & Windows (64-bit, ARM >= Node 16) | Last major version with Windows support. |
| **`3.2.5`** (`npm i node-libxml@3.2.5`) | Node 4, 6, 8 (legacy LTS) | Linux, macOS & Windows | Pre-N-API legacy release. |

> [!WARNING]
> **Version 6.0.0+** is built and tested for **Node.js v26** on **Linux and macOS** (`x64` / `arm64`) and is **not compatible with Windows**. If you need Windows support, install `node-libxml@5`.

---

## Features

- Well-formedness check with detailed error reporting
- XML validation against **DTD** and **XSD (Schema)**
- DOCTYPE metadata extraction (`name`, `externalId`, `systemId`)
- XPath evaluation (`boolean`, `number`, `string`, node sets, etc.)
- Load XML from a file path or a string

## Requirements

- Fully bundled with `libxml2` — no external runtime dependencies required.
- **64-bit only** (`x64` / `arm64`).
- **v6.x**: Linux & macOS only (Windows is **not** supported).

## Why `node-libxml`?

Unlike [libxmljs], `node-libxml` is designed for high-throughput validation workflows:

- **DTD validation**: Validate XML documents against DTDs (unsupported in `libxmljs`).
- **Non-throwing well-formedness checks**: Well-formedness errors are captured in `libxml.wellformedErrors` instead of throwing uncaught exceptions.
- **Parallel-friendly**: Works cleanly in parallel worker/forked processes.
- **Flexible input**: Load XML from a file path or directly from a string.
- **Faster batch validation**: Load a DTD or XSD schema into memory **once** and validate multiple XML documents against it without reloading the schema each time.

---

## Installation

```bash
npm install node-libxml
```

> **Note (macOS):** If `SDKROOT` in your shell points to an outdated or missing macOS SDK when compiling from source, run `unset SDKROOT` before `npm install`.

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
Frees all `libxml2` memory (XML, DTDs, schemas) and runs `xmlCleanupParser()`.

---

## Contributing

```bash
npm install
npm run compile
npm test
```

All tests should pass before opening a pull request.

[libxml2]: https://gitlab.gnome.org/GNOME/libxml2
[libxmljs]: https://github.com/libxmljs/libxmljs
