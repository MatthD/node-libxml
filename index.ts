import { existsSync } from "fs";
import { join } from "path";

function loadNativeBinding(): { Libxml: any } {
  const { platform, arch } = process;
  let targetSuffix: string;

  switch (platform) {
    case "darwin":
      targetSuffix = arch === "arm64" ? "darwin-arm64" : "darwin-x64";
      break;
    case "win32":
      targetSuffix = arch === "arm64" ? "win32-arm64-msvc" : "win32-x64-msvc";
      break;
    case "linux":
      targetSuffix = arch === "arm64" ? "linux-arm64-gnu" : "linux-x64-gnu";
      break;
    default:
      throw new Error(`Unsupported OS: ${platform}, architecture: ${arch}`);
  }

  const localPath = join(__dirname, `node-libxml.${targetSuffix}.node`);
  if (existsSync(localPath)) {
    // eslint-disable-next-line @typescript-eslint/no-var-requires
    return require(localPath);
  }

  const pkgName = `node-libxml-${targetSuffix}`;
  try {
    // eslint-disable-next-line @typescript-eslint/no-var-requires
    return require(pkgName);
  } catch (err) {
    throw new Error(
      `Failed to load native binding (${localPath} or ${pkgName}): ${
        err instanceof Error ? err.message : String(err)
      }`
    );
  }
}

export const Libxml = loadNativeBinding().Libxml;
