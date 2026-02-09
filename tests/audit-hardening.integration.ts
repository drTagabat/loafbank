import { strict as assert } from "node:assert";
import fs from "node:fs";
import path from "node:path";

function readRepoFile(relativePath: string): string {
  const absolutePath = path.join(process.cwd(), relativePath);
  return fs.readFileSync(absolutePath, "utf8");
}

describe("Audit hardening checks", () => {
  it("removes disabled admin entrypoints from program surface", () => {
    const libRs = readRepoFile("programs/loafbank_lending/src/lib.rs");

    const removedEntrypoints = [
      "pub fn update_sol_vault(",
      "pub fn admin_transfer_to_protocol(",
      "pub fn withdraw_buyback_loafcat(",
      "pub fn admin_reward_vault_transfer(",
    ];

    for (const entrypoint of removedEntrypoints) {
      assert.equal(
        libRs.includes(entrypoint),
        false,
        `Expected '${entrypoint}' to be absent from program entrypoints`
      );
    }
  });

  it("uses Unauthorized in emergency admin gate", () => {
    const source = readRepoFile(
      "programs/loafbank_lending/src/instructions/set_emergency_mode.rs"
    );

    assert.equal(
      source.includes("ErrorCode::Unauthorized"),
      true,
      "Emergency admin gate must use Unauthorized"
    );
    assert.equal(
      source.includes("ErrorCode::InsufficientBalance"),
      false,
      "Emergency admin gate must not use InsufficientBalance"
    );
  });

  it("excludes disabled admin modules from instruction exports", () => {
    const modRs = readRepoFile("programs/loafbank_lending/src/instructions/mod.rs");

    const removedModules = [
      "pub mod admin_reward_vault_transfer;",
      "pub mod admin_vault_transfer;",
      "pub mod update_sol_vaults;",
    ];

    for (const moduleLine of removedModules) {
      assert.equal(
        modRs.includes(moduleLine),
        false,
        `Expected '${moduleLine}' to be absent from instructions mod`
      );
    }
  });
});
