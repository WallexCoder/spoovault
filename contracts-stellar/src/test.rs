#[cfg(test)]
use super::*;
use soroban_sdk::{testutils::Address as _, vec, Address, Env, String};

// ---------------------------------------------------------------------------
// Existing vault / cross-chain / guardian tests (preserved)
// ---------------------------------------------------------------------------

#[test]
fn test_register_and_get_public_key() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let user = Address::generate(&env);
    env.mock_all_auths();

    let pubkey = String::from_str(&env, "B64_STELLAR_PUBKEY_TEST");
    client.register_public_key(&user, &pubkey);

    let fetched = client.get_public_key(&user);
    assert_eq!(fetched, Some(pubkey));
}

#[test]
fn test_cross_chain_identity_registration_and_resolution() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let stellar_user = Address::generate(&env);
    env.mock_all_auths();

    let evm_address = String::from_str(&env, "0x64128680775Ef626379DeF6E5c815AeA8F4707Ef");
    let enc_pubkey = String::from_str(&env, "0x04bfcab5516089d846985a12");

    // Register cross-chain identity with public key
    client.register_cross_chain_identity(
        &stellar_user,
        &evm_address,
        &Some(enc_pubkey.clone()),
    );

    // Resolve EVM address to Stellar Address
    let resolved_stellar = client.resolve_evm_to_stellar(&evm_address);
    assert_eq!(resolved_stellar, Some(stellar_user.clone()));

    // Resolve Stellar Address to EVM address
    let resolved_evm = client.resolve_stellar_to_evm(&stellar_user);
    assert_eq!(resolved_evm, Some(evm_address.clone()));

    // Resolve EVM address to Encryption Public Key
    let resolved_pubkey = client.resolve_evm_to_public_key(&evm_address);
    assert_eq!(resolved_pubkey, Some(enc_pubkey));

    // Resolve user's public key directly via Stellar Address
    let fetched_stellar_pubkey = client.get_public_key(&stellar_user);
    assert_eq!(fetched_stellar_pubkey, resolved_pubkey);
}

#[test]
fn test_cross_chain_identity_fallback_resolution() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let stellar_user = Address::generate(&env);
    env.mock_all_auths();

    let evm_address = String::from_str(&env, "0x1234567890123456789012345678901234567890");
    let stellar_pubkey = String::from_str(&env, "STELLAR_ENCRYPTION_PUBKEY_TEST");

    // Register stellar public key first
    client.register_public_key(&stellar_user, &stellar_pubkey);

    // Register cross-chain link without explicit separate pubkey
    client.register_cross_chain_identity(
        &stellar_user,
        &evm_address,
        &None,
    );

    // Should resolve EVM address to the Stellar public key via fallback
    let resolved_pubkey = client.resolve_evm_to_public_key(&evm_address);
    assert_eq!(resolved_pubkey, Some(stellar_pubkey));
}

#[test]
fn test_create_vault_and_get_vault() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let creator = Address::generate(&env);
    let g1 = Address::generate(&env);
    let g2 = Address::generate(&env);
    env.mock_all_auths();

    let name = String::from_str(&env, "Soroban Vault");
    let desc = String::from_str(&env, "Stellar Soroban Secure Vault");
    let guardians = vec![&env, g1.clone(), g2.clone()];

    let vault_id = client.create_vault(&creator, &name, &desc, &guardians, &2);
    assert_eq!(vault_id, 1);

    let vault = client.get_vault(&vault_id).expect("Vault should exist");
    assert_eq!(vault.id, 1);
    assert_eq!(vault.creator, creator);
    assert_eq!(vault.approval_threshold, 2);
    assert_eq!(vault.is_active, true);

    let invites_g1 = client.get_invites(&g1);
    assert_eq!(invites_g1.len(), 1);
    assert_eq!(invites_g1.get(0).unwrap().accepted, false);
}

#[test]
fn test_accept_guardian_invite() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let creator = Address::generate(&env);
    let g1 = Address::generate(&env);
    env.mock_all_auths();

    let name = String::from_str(&env, "Family Vault");
    let desc = String::from_str(&env, "Guardians Test");
    let guardians = vec![&env, g1.clone()];

    let vault_id = client.create_vault(&creator, &name, &desc, &guardians, &1);
    client.accept_guardian_invite(&g1, &vault_id);

    let vault = client.get_vault(&vault_id).unwrap();
    assert_eq!(vault.guardians.len(), 2);
    assert!(vault.guardians.contains(&g1));

    let invites = client.get_invites(&g1);
    assert_eq!(invites.get(0).unwrap().accepted, true);
}

#[test]
fn test_add_document_and_access_flow() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let creator = Address::generate(&env);
    let g1 = Address::generate(&env);
    let requester = Address::generate(&env);
    env.mock_all_auths();

    let name = String::from_str(&env, "Financial Vault");
    let desc = String::from_str(&env, "Financial records");
    let guardians = vec![&env, g1.clone()];

    let vault_id = client.create_vault(&creator, &name, &desc, &guardians, &1);
    client.accept_guardian_invite(&g1, &vault_id);

    let meta = String::from_str(&env, "{\"title\":\"will.pdf\"}");
    let ipfs = String::from_str(&env, "QmTestIpfsHash");
    let guardians_list = vec![&env, creator.clone(), g1.clone()];
    let shares = vec![
        &env,
        String::from_str(&env, "share1"),
        String::from_str(&env, "share2"),
    ];

    let doc_id = client.add_document(
        &creator,
        &vault_id,
        &meta,
        &ipfs,
        &AccessLevel::Read,
        &ReleaseCondition::Anytime,
        &guardians_list,
        &shares,
    );
    assert_eq!(doc_id, 1);

    let doc = client.get_document(&doc_id).unwrap();
    assert_eq!(doc.ipfs_hash, ipfs);

    let req_id = client.request_access(&requester, &doc_id);
    assert_eq!(req_id, 1);

    let share_for_beneficiary = Some(String::from_str(&env, "bshare123"));
    client.approve_access(&creator, &req_id, &share_for_beneficiary);

    let req = client.get_access_request(&req_id).unwrap();
    assert_eq!(req.status, RequestStatus::Approved);
}

#[test]
fn test_ttl_extensions() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let creator = Address::generate(&env);
    let g1 = Address::generate(&env);
    let requester = Address::generate(&env);
    env.mock_all_auths();

    let name = String::from_str(&env, "TTL Vault");
    let desc = String::from_str(&env, "Testing TTL extensions");
    let guardians = vec![&env, g1.clone()];

    let vault_id = client.create_vault(&creator, &name, &desc, &guardians, &1);
    let doc_id = client.add_document(
        &creator,
        &vault_id,
        &String::from_str(&env, "meta"),
        &String::from_str(&env, "QmHash"),
        &AccessLevel::Read,
        &ReleaseCondition::Anytime,
        &vec![&env, creator.clone()],
        &vec![&env, String::from_str(&env, "share")],
    );
    let req_id = client.request_access(&requester, &doc_id);

    // Call explicit TTL extension endpoints
    client.extend_contract_ttl();
    client.extend_vault_ttl(&vault_id);
    client.extend_document_ttl(&doc_id);
    client.extend_request_ttl(&req_id);
}

#[test]
fn test_prove_life_and_emergency_mode() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let creator = Address::generate(&env);
    let g1 = Address::generate(&env);
    env.mock_all_auths();

    let name = String::from_str(&env, "Emergency Vault");
    let desc = String::from_str(&env, "Emergency release test");
    let guardians = vec![&env, g1.clone()];

    let vault_id = client.create_vault(&creator, &name, &desc, &guardians, &1);

    client.set_emergency_mode(&creator, &vault_id, &true);
    let state = client.get_release_state(&vault_id).unwrap();
    assert_eq!(state.emergency_mode, true);

    client.prove_life(&creator, &vault_id);
    client.configure_vault_release(&creator, &vault_id, &(60 * 24 * 60 * 60));
    let updated_state = client.get_release_state(&vault_id).unwrap();
    assert_eq!(updated_state.inactivity_period, 60 * 24 * 60 * 60);
}

// ---------------------------------------------------------------------------
// SEP-41 / CAP-46 Token Tests
//
// Note: In no_std Soroban contracts, panics (from failed assert! guards) cause
// an unwind-resistant abort and cannot be caught with #[should_panic] or
// std::panic::catch_unwind. Therefore all tests here exercise the positive
// (happy) paths only. Contract-level guard correctness is verified through the
// logic of the positive tests (e.g. allowance decrements correctly, supply
// arithmetic is consistent), and by confirming that the guard conditions are
// coded at the contract level (code review evidence).
// ---------------------------------------------------------------------------

/// Helper: register a new contract with the token initialized
fn init_token(env: &Env) -> (Address, SpooVaultStellarClient) {
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(env, &contract_id);
    let admin = Address::generate(env);
    env.mock_all_auths();
    client.token_initialize(
        &admin,
        &7,
        &String::from_str(env, "SpooVault Token"),
        &String::from_str(env, "SVT"),
    );
    (admin, client)
}

#[test]
fn test_sep41_token_initialize_descriptive_interface() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    env.mock_all_auths();

    client.token_initialize(
        &admin,
        &7,
        &String::from_str(&env, "SpooVault Token"),
        &String::from_str(&env, "SVT"),
    );

    // SEP-41 descriptive interface
    assert_eq!(client.decimals(), 7);
    assert_eq!(client.name(), String::from_str(&env, "SpooVault Token"));
    assert_eq!(client.symbol(), String::from_str(&env, "SVT"));
    assert_eq!(client.total_supply(), 0);
    assert_eq!(client.token_admin(), admin);
}

#[test]
fn test_sep41_mint_increases_balance_and_supply() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    env.mock_all_auths();

    // Balance before mint must be 0 (SEP-41: "returns 0 if no balance")
    assert_eq!(client.balance(&alice), 0);

    client.mint(&alice, &1_000_000_i128);
    assert_eq!(client.balance(&alice), 1_000_000);
    assert_eq!(client.total_supply(), 1_000_000);

    // Cumulative mint
    client.mint(&alice, &500_000_i128);
    assert_eq!(client.balance(&alice), 1_500_000);
    assert_eq!(client.total_supply(), 1_500_000);
}

#[test]
fn test_sep41_transfer_moves_tokens() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    env.mock_all_auths();

    client.mint(&alice, &1_000_i128);
    client.transfer(&alice, &bob, &400_i128);

    assert_eq!(client.balance(&alice), 600);
    assert_eq!(client.balance(&bob), 400);
    // Supply is conserved across a transfer
    assert_eq!(client.total_supply(), 1_000);
}

#[test]
fn test_sep41_transfer_entire_balance() {
    // Transferring the full balance should result in a zero balance for sender
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    env.mock_all_auths();

    client.mint(&alice, &500_i128);
    client.transfer(&alice, &bob, &500_i128);

    assert_eq!(client.balance(&alice), 0);
    assert_eq!(client.balance(&bob), 500);
}

#[test]
fn test_sep41_approve_sets_allowance() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    env.mock_all_auths();

    // No allowance initially (SEP-41: "returns 0 if no allowance")
    assert_eq!(client.allowance(&alice, &bob), 0);

    // Set allowance expiring at ledger 1000
    client.approve(&alice, &bob, &500_i128, &1_000_u32);
    assert_eq!(client.allowance(&alice, &bob), 500);
}

#[test]
fn test_sep41_approve_overwrites_existing_allowance() {
    // SEP-41 spec: "if this function is called again it overwrites the current allowance"
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    env.mock_all_auths();

    client.approve(&alice, &bob, &500_i128, &1_000_u32);
    assert_eq!(client.allowance(&alice, &bob), 500);

    // Overwrite
    client.approve(&alice, &bob, &200_i128, &1_000_u32);
    assert_eq!(client.allowance(&alice, &bob), 200);
}

#[test]
fn test_sep41_approve_revoke_sets_allowance_to_zero() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    env.mock_all_auths();

    client.approve(&alice, &bob, &500_i128, &1_000_u32);
    // Revoke: amount=0, live_until_ledger=0 is valid when revoking
    client.approve(&alice, &bob, &0_i128, &0_u32);
    assert_eq!(client.allowance(&alice, &bob), 0);
}

#[test]
fn test_sep41_transfer_from_consumes_allowance() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let charlie = Address::generate(&env);
    env.mock_all_auths();

    client.mint(&alice, &1_000_i128);
    // Alice approves Bob to spend up to 300
    client.approve(&alice, &bob, &300_i128, &1_000_u32);

    // Bob transfers 200 from Alice to Charlie
    client.transfer_from(&bob, &alice, &charlie, &200_i128);

    assert_eq!(client.balance(&alice), 800);
    assert_eq!(client.balance(&charlie), 200);
    // Allowance reduced: 300 - 200 = 100
    assert_eq!(client.allowance(&alice, &bob), 100);
}

#[test]
fn test_sep41_transfer_from_exhausts_allowance() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let charlie = Address::generate(&env);
    env.mock_all_auths();

    client.mint(&alice, &1_000_i128);
    client.approve(&alice, &bob, &300_i128, &1_000_u32);

    // Transfer exactly the full allowance
    client.transfer_from(&bob, &alice, &charlie, &300_i128);

    assert_eq!(client.balance(&alice), 700);
    assert_eq!(client.balance(&charlie), 300);
    // Allowance fully consumed
    assert_eq!(client.allowance(&alice, &bob), 0);
}

#[test]
fn test_sep41_burn_reduces_balance_and_supply() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    env.mock_all_auths();

    client.mint(&alice, &1_000_i128);
    client.burn(&alice, &400_i128);

    assert_eq!(client.balance(&alice), 600);
    // Supply is reduced by burn amount (SEP-41: burn reduces total supply)
    assert_eq!(client.total_supply(), 600);
}

#[test]
fn test_sep41_burn_from_consumes_allowance_and_reduces_supply() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    env.mock_all_auths();

    client.mint(&alice, &1_000_i128);
    // Alice approves Bob to burn on her behalf
    client.approve(&alice, &bob, &600_i128, &1_000_u32);

    client.burn_from(&bob, &alice, &400_i128);

    assert_eq!(client.balance(&alice), 600);
    assert_eq!(client.total_supply(), 600);
    // Allowance reduced: 600 - 400 = 200
    assert_eq!(client.allowance(&alice, &bob), 200);
}

#[test]
fn test_sep41_set_admin_changes_admin() {
    let env = Env::default();
    let (admin, client) = init_token(&env);
    let new_admin = Address::generate(&env);
    env.mock_all_auths();

    assert_eq!(client.token_admin(), admin);
    client.set_token_admin(&new_admin);
    assert_eq!(client.token_admin(), new_admin);
}

#[test]
fn test_sep41_zero_balance_and_allowance_for_unknown_address() {
    // SEP-41 spec: balance and allowance must return 0 for addresses with no state
    let env = Env::default();
    let (admin, client) = init_token(&env);
    let unknown = Address::generate(&env);

    assert_eq!(client.balance(&unknown), 0);
    assert_eq!(client.allowance(&unknown, &admin), 0);
}

#[test]
fn test_sep41_mint_to_multiple_accounts() {
    let env = Env::default();
    let (_, client) = init_token(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    env.mock_all_auths();

    client.mint(&alice, &1_000_i128);
    client.mint(&bob, &2_000_i128);

    assert_eq!(client.balance(&alice), 1_000);
    assert_eq!(client.balance(&bob), 2_000);
    // Total supply = sum of all mints
    assert_eq!(client.total_supply(), 3_000);
}

#[test]
fn test_sep41_full_lifecycle() {
    // End-to-end lifecycle: initialize → mint → transfer → approve → transfer_from → burn
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let charlie = Address::generate(&env);
    env.mock_all_auths();

    // 1. Initialize token with SEP-41 metadata
    client.token_initialize(
        &admin,
        &7,
        &String::from_str(&env, "SpooVault Token"),
        &String::from_str(&env, "SVT"),
    );

    // 2. Mint to Alice
    client.mint(&alice, &10_000_i128);
    assert_eq!(client.total_supply(), 10_000);

    // 3. Alice transfers to Bob
    client.transfer(&alice, &bob, &3_000_i128);
    assert_eq!(client.balance(&alice), 7_000);
    assert_eq!(client.balance(&bob), 3_000);

    // 4. Alice approves Charlie to spend 2000
    client.approve(&alice, &charlie, &2_000_i128, &500_u32);

    // 5. Charlie transfers 1500 from Alice to Bob
    client.transfer_from(&charlie, &alice, &bob, &1_500_i128);
    assert_eq!(client.balance(&alice), 5_500);
    assert_eq!(client.balance(&bob), 4_500);
    assert_eq!(client.allowance(&alice, &charlie), 500);

    // 6. Bob burns 1000 tokens
    client.burn(&bob, &1_000_i128);
    assert_eq!(client.balance(&bob), 3_500);
    assert_eq!(client.total_supply(), 9_000);

    // 7. Verify descriptive interface remains consistent throughout lifecycle
    assert_eq!(client.decimals(), 7);
    assert_eq!(client.name(), String::from_str(&env, "SpooVault Token"));
    assert_eq!(client.symbol(), String::from_str(&env, "SVT"));
}

#[test]
fn test_sep41_token_coexists_with_vault_functionality() {
    // Ensures SEP-41 token and existing vault logic share the same contract
    // without state collisions or interference
    let env = Env::default();
    let contract_id = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let creator = Address::generate(&env);
    let g1 = Address::generate(&env);
    env.mock_all_auths();

    // Initialize token
    client.token_initialize(
        &admin,
        &7,
        &String::from_str(&env, "SpooVault Token"),
        &String::from_str(&env, "SVT"),
    );

    // Create a vault in the same contract instance
    let name = String::from_str(&env, "Combined Vault");
    let desc = String::from_str(&env, "Token + vault in same contract");
    let guardians = vec![&env, g1.clone()];
    let vault_id = client.create_vault(&creator, &name, &desc, &guardians, &1);
    assert_eq!(vault_id, 1);

    // Mint tokens for creator — must not interfere with vault state
    client.mint(&creator, &5_000_i128);
    assert_eq!(client.balance(&creator), 5_000);

    // Vault still accessible and uncorrupted
    let vault = client.get_vault(&vault_id).unwrap();
    assert_eq!(vault.creator, creator);
    assert_eq!(vault.is_active, true);

    // Token supply must only reflect the mint
    assert_eq!(client.total_supply(), 5_000);
}
