import fs from "node:fs";
import {
  createHash,
  createPrivateKey,
  createPublicKey,
  sign,
} from "node:crypto";
const key = createPrivateKey(fs.readFileSync(process.argv[2]));
const pub = createPublicKey(key)
  .export({ type: "spki", format: "der" })
  .subarray(-32);
if (!pub.equals(fs.readFileSync("src/publisher.bin")))
  throw Error("Wrong release key");
const data = fs.readFileSync("TwitchPing.exe");
const version = fs
  .readFileSync("Cargo.toml", "utf8")
  .match(/^version\s*=\s*"([0-9.]+)"/m)[1];
const size = data.length,
  sha256 = createHash("sha256").update(data).digest("hex");
const signature = [
  ...sign(
    null,
    Buffer.from(
      "TwitchPing/windows-x64/" + version + "/" + size + "/" + sha256,
    ),
    key,
  ),
];
fs.writeFileSync(
  "twitchping.json",
  JSON.stringify({ version, size, sha256, signature }),
);
