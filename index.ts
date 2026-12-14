import { existsSync } from "fs";
import { join } from "path";

function loadNativeBinding(): { Libxml: any } {
  const { platform, arch } = process;
  let localFile: string;

  switch (platform) {
    case "darwin":
      localFile = arch === "arm64" ? "node-libxml.darwin-arm64.node" : "node-libxml.darwin-x64.node";
      break;
    case "win32":
      localFile =
        arch === "arm64"
          ? "node-libxml.win32-arm64-msvc.node"
          : "node-libxml.win32-x64-msvc.node";
      break;
    case "linux":
      localFile =
        arch === "arm64"
          ? "node-libxml.linux-arm64-gnu.node"
          : "node-libxml.linux-x64-gnu.node";
      break;
    default:
      throw new Error(`Unsupported OS: ${platform}, architecture: ${arch}`);
  }

  const localPath = join(__dirname, localFile);
  if (existsSync(localPath)) {
    // eslint-disable-next-line @typescript-eslint/no-var-requires
    return require(localPath);
  }

  throw new Error(`Failed to load native binding: ${localPath} not found`);
}

export const Libxml = loadNativeBinding().Libxml;
