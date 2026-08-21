/**
 * Tests for the SEP-41 / CAP-46 fungible token interface in stellarService.
 *
 * All tests run against the in-memory mock layer (no Soroban contract deployed).
 * The mock layer mirrors the same accounting rules as the on-chain contract so
 * it exercises both the service API surface and the business logic.
 */
import { beforeEach, describe, it, expect } from 'vitest';
import { stellarService, clearAllMockStorage } from '../services/stellar.service';

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const ALICE = 'GBZXN7PIRZGNMHGA72STUFTOAITGM522NM3TVYLZMJOXOALPUYSTZFEF';
const BOB = 'GDJNX7PIRZGNMHGA72STUFTOAITGM522NM3TVYLZMJOXOALPUYSTZFEF';
const CHARLIE = 'GDCZXN7PIRZGNMHGA72STUFTOAITGM522NM3TVYLZMJOXOALPUYSTZFE';
const ADMIN = 'GCCZXN7PIRZGNMHGA72STUFTOAITGM522NM3TVYLZMJOXOALPUYSTZFE';

/** Inject a mock Freighter so the service believes a wallet is connected. */
const connectAs = (address: string) => {
  stellarService.setMockFreighter({
    isConnected: async () => true,
    getAddress: async () => address,
  });
};

/** Initialise service + token and connect wallet as ALICE. */
const bootstrapToken = async (
  admin = ADMIN,
  name = 'SpooVault Token',
  symbol = 'SVT',
  decimals = 7
) => {
  connectAs(admin);
  await stellarService.initialize();
  await stellarService.tokenInitialize(admin, decimals, name, symbol);
};

// ---------------------------------------------------------------------------
// Reset mock storage between tests
// ---------------------------------------------------------------------------

beforeEach(() => {
  // Wipe all mock storage (in-memory + localStorage) so each test starts
  // from a clean state. clearAllMockStorage is exported from the service
  // specifically for this purpose.
  clearAllMockStorage();
  stellarService.clear();
});

// ---------------------------------------------------------------------------
// SEP-41 token_initialize
// ---------------------------------------------------------------------------

describe('SEP-41 tokenInitialize', () => {
  it('should set metadata readable via the descriptive interface', async () => {
    await bootstrapToken();

    expect(await stellarService.tokenDecimals()).toBe(7);
    expect(await stellarService.tokenName()).toBe('SpooVault Token');
    expect(await stellarService.tokenSymbol()).toBe('SVT');
    expect(await stellarService.tokenTotalSupply()).toBe(0);
    expect(await stellarService.tokenAdmin()).toBe(ADMIN);
  });

  it('should reject a second initialization attempt', async () => {
    await bootstrapToken();
    await expect(
      stellarService.tokenInitialize(ADMIN, 7, 'SpooVault Token', 'SVT')
    ).rejects.toThrow('Token already initialized');
  });
});

// ---------------------------------------------------------------------------
// SEP-41 token admin management
// ---------------------------------------------------------------------------

describe('SEP-41 setTokenAdmin', () => {
  it('should update the admin address', async () => {
    await bootstrapToken();
    expect(await stellarService.tokenAdmin()).toBe(ADMIN);

    await stellarService.setTokenAdmin(ALICE);
    expect(await stellarService.tokenAdmin()).toBe(ALICE);
  });
});

// ---------------------------------------------------------------------------
// SEP-41 mint
// ---------------------------------------------------------------------------

describe('SEP-41 tokenMint', () => {
  it('should increase balance and total supply', async () => {
    await bootstrapToken();

    expect(await stellarService.tokenBalance(ALICE)).toBe(0);

    await stellarService.tokenMint(ALICE, 1_000_000);
    expect(await stellarService.tokenBalance(ALICE)).toBe(1_000_000);
    expect(await stellarService.tokenTotalSupply()).toBe(1_000_000);
  });

  it('should accumulate successive mints', async () => {
    await bootstrapToken();

    await stellarService.tokenMint(ALICE, 500);
    await stellarService.tokenMint(ALICE, 300);

    expect(await stellarService.tokenBalance(ALICE)).toBe(800);
    expect(await stellarService.tokenTotalSupply()).toBe(800);
  });

  it('should mint to multiple accounts independently', async () => {
    await bootstrapToken();

    await stellarService.tokenMint(ALICE, 1_000);
    await stellarService.tokenMint(BOB, 2_000);

    expect(await stellarService.tokenBalance(ALICE)).toBe(1_000);
    expect(await stellarService.tokenBalance(BOB)).toBe(2_000);
    expect(await stellarService.tokenTotalSupply()).toBe(3_000);
  });

  it('should reject a mint with amount <= 0', async () => {
    await bootstrapToken();
    await expect(stellarService.tokenMint(ALICE, 0)).rejects.toThrow();
    await expect(stellarService.tokenMint(ALICE, -100)).rejects.toThrow();
  });
});

// ---------------------------------------------------------------------------
// SEP-41 balance
// ---------------------------------------------------------------------------

describe('SEP-41 tokenBalance', () => {
  it('should return 0 for an address with no balance', async () => {
    await bootstrapToken();
    expect(await stellarService.tokenBalance(CHARLIE)).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// SEP-41 transfer
// ---------------------------------------------------------------------------

describe('SEP-41 tokenTransfer', () => {
  it('should move tokens between accounts', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 1_000);

    // Connect as Alice to transfer
    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenTransfer(BOB, 400);

    expect(await stellarService.tokenBalance(ALICE)).toBe(600);
    expect(await stellarService.tokenBalance(BOB)).toBe(400);
    // Supply must not change on transfer
    expect(await stellarService.tokenTotalSupply()).toBe(1_000);
  });

  it('should allow transferring the entire balance', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 500);

    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenTransfer(BOB, 500);

    expect(await stellarService.tokenBalance(ALICE)).toBe(0);
    expect(await stellarService.tokenBalance(BOB)).toBe(500);
  });

  it('should reject a transfer that exceeds the balance', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 100);

    connectAs(ALICE);
    await stellarService.initialize();
    await expect(stellarService.tokenTransfer(BOB, 500)).rejects.toThrow('Insufficient balance');
  });

  it('should reject a transfer without a connected wallet', async () => {
    await bootstrapToken();
    stellarService.clear(); // Disconnect wallet
    await expect(stellarService.tokenTransfer(BOB, 100)).rejects.toThrow('Wallet not connected');
  });

  it('should reject a non-positive amount', async () => {
    await bootstrapToken();
    connectAs(ALICE);
    await stellarService.initialize();
    await expect(stellarService.tokenTransfer(BOB, 0)).rejects.toThrow();
  });
});

// ---------------------------------------------------------------------------
// SEP-41 approve / allowance
// ---------------------------------------------------------------------------

describe('SEP-41 tokenApprove / tokenAllowance', () => {
  it('should return 0 when no allowance is set', async () => {
    await bootstrapToken();
    expect(await stellarService.tokenAllowance(ALICE, BOB)).toBe(0);
  });

  it('should set an allowance readable via tokenAllowance', async () => {
    await bootstrapToken();
    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenApprove(BOB, 500, 1_000);

    expect(await stellarService.tokenAllowance(ALICE, BOB)).toBe(500);
  });

  it('should overwrite an existing allowance (SEP-41 spec)', async () => {
    await bootstrapToken();
    connectAs(ALICE);
    await stellarService.initialize();

    await stellarService.tokenApprove(BOB, 500, 1_000);
    await stellarService.tokenApprove(BOB, 200, 1_000);

    expect(await stellarService.tokenAllowance(ALICE, BOB)).toBe(200);
  });

  it('should revoke an allowance by setting amount to 0', async () => {
    await bootstrapToken();
    connectAs(ALICE);
    await stellarService.initialize();

    await stellarService.tokenApprove(BOB, 500, 1_000);
    await stellarService.tokenApprove(BOB, 0, 0);

    expect(await stellarService.tokenAllowance(ALICE, BOB)).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// SEP-41 transfer_from
// ---------------------------------------------------------------------------

describe('SEP-41 tokenTransferFrom', () => {
  it('should move tokens and reduce the allowance', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 1_000);

    // Alice approves Bob
    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenApprove(BOB, 300, 1_000);

    // Bob uses his allowance
    connectAs(BOB);
    await stellarService.initialize();
    await stellarService.tokenTransferFrom(ALICE, CHARLIE, 200);

    expect(await stellarService.tokenBalance(ALICE)).toBe(800);
    expect(await stellarService.tokenBalance(CHARLIE)).toBe(200);
    // Allowance reduced: 300 - 200 = 100
    expect(await stellarService.tokenAllowance(ALICE, BOB)).toBe(100);
  });

  it('should exhaust the allowance when full amount is transferred', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 1_000);

    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenApprove(BOB, 300, 1_000);

    connectAs(BOB);
    await stellarService.initialize();
    await stellarService.tokenTransferFrom(ALICE, CHARLIE, 300);

    expect(await stellarService.tokenAllowance(ALICE, BOB)).toBe(0);
  });

  it('should reject a transfer_from exceeding the allowance', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 1_000);

    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenApprove(BOB, 100, 1_000);

    connectAs(BOB);
    await stellarService.initialize();
    await expect(
      stellarService.tokenTransferFrom(ALICE, CHARLIE, 500)
    ).rejects.toThrow('Insufficient allowance');
  });
});

// ---------------------------------------------------------------------------
// SEP-41 burn
// ---------------------------------------------------------------------------

describe('SEP-41 tokenBurn', () => {
  it('should reduce balance and total supply', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 1_000);

    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenBurn(400);

    expect(await stellarService.tokenBalance(ALICE)).toBe(600);
    // SEP-41: burn reduces total supply
    expect(await stellarService.tokenTotalSupply()).toBe(600);
  });

  it('should reject a burn that exceeds the balance', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 100);

    connectAs(ALICE);
    await stellarService.initialize();
    await expect(stellarService.tokenBurn(500)).rejects.toThrow('Insufficient balance');
  });

  it('should reject a non-positive burn amount', async () => {
    await bootstrapToken();
    connectAs(ALICE);
    await stellarService.initialize();
    await expect(stellarService.tokenBurn(0)).rejects.toThrow();
  });
});

// ---------------------------------------------------------------------------
// SEP-41 burn_from
// ---------------------------------------------------------------------------

describe('SEP-41 tokenBurnFrom', () => {
  it('should burn from owner using spender allowance', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 1_000);

    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenApprove(BOB, 600, 1_000);

    connectAs(BOB);
    await stellarService.initialize();
    await stellarService.tokenBurnFrom(ALICE, 400);

    expect(await stellarService.tokenBalance(ALICE)).toBe(600);
    expect(await stellarService.tokenTotalSupply()).toBe(600);
    // Allowance reduced: 600 - 400 = 200
    expect(await stellarService.tokenAllowance(ALICE, BOB)).toBe(200);
  });

  it('should reject a burn_from exceeding the allowance', async () => {
    await bootstrapToken();
    await stellarService.tokenMint(ALICE, 1_000);

    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenApprove(BOB, 100, 1_000);

    connectAs(BOB);
    await stellarService.initialize();
    await expect(stellarService.tokenBurnFrom(ALICE, 500)).rejects.toThrow('Insufficient allowance');
  });
});

// ---------------------------------------------------------------------------
// End-to-end lifecycle
// ---------------------------------------------------------------------------

describe('SEP-41 full lifecycle', () => {
  it('should handle init → mint → transfer → approve → transfer_from → burn', async () => {
    await bootstrapToken();

    // Mint to Alice
    await stellarService.tokenMint(ALICE, 10_000);
    expect(await stellarService.tokenTotalSupply()).toBe(10_000);

    // Alice transfers to Bob
    connectAs(ALICE);
    await stellarService.initialize();
    await stellarService.tokenTransfer(BOB, 3_000);
    expect(await stellarService.tokenBalance(ALICE)).toBe(7_000);
    expect(await stellarService.tokenBalance(BOB)).toBe(3_000);

    // Alice approves Charlie
    await stellarService.tokenApprove(CHARLIE, 2_000, 500);

    // Charlie transfers from Alice to Bob
    connectAs(CHARLIE);
    await stellarService.initialize();
    await stellarService.tokenTransferFrom(ALICE, BOB, 1_500);
    expect(await stellarService.tokenBalance(ALICE)).toBe(5_500);
    expect(await stellarService.tokenBalance(BOB)).toBe(4_500);
    expect(await stellarService.tokenAllowance(ALICE, CHARLIE)).toBe(500);

    // Bob burns 1000
    connectAs(BOB);
    await stellarService.initialize();
    await stellarService.tokenBurn(1_000);
    expect(await stellarService.tokenBalance(BOB)).toBe(3_500);
    expect(await stellarService.tokenTotalSupply()).toBe(9_000);

    // Verify descriptive interface
    expect(await stellarService.tokenDecimals()).toBe(7);
    expect(await stellarService.tokenName()).toBe('SpooVault Token');
    expect(await stellarService.tokenSymbol()).toBe('SVT');
  });
});
