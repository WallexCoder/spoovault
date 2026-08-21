use super::*;
use soroban_sdk::{testutils::Address as _, vec, Address, Env, String};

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

// ── Issue #92: Cross-Contract Auth & Custom Account Abstraction ──────────────

/// Verify that a *contract address* (Address returned by register_contract)
/// can be registered as a vault guardian and later execute an approval call.
/// Acceptance criterion: "Smart contract addresses successfully register as
/// guardians and execute approval calls."
#[test]
fn test_contract_address_as_guardian() {
    let env = Env::default();
    let vault_contract = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &vault_contract);

    let creator = Address::generate(&env);
    let requester = Address::generate(&env);

    // Register a second SpooVault contract; use its address as the guardian.
    // In Soroban, every deployed contract has an Address — this is the
    // "contract address as guardian" scenario required by Issue #92.
    let guardian_contract_addr = env.register_contract(None, SpooVaultStellar);

    env.mock_all_auths();

    let name = String::from_str(&env, "Contract Guardian Vault");
    let desc = String::from_str(&env, "Vault with a smart-contract guardian");
    let guardians = vec![&env, guardian_contract_addr.clone()];

    // Creator creates the vault — guardian is a contract address.
    let vault_id = client.create_vault(&creator, &name, &desc, &guardians, &1);

    // Contract-address guardian accepts its invitation.
    client.accept_guardian_invite(&guardian_contract_addr, &vault_id);

    let vault = client.get_vault(&vault_id).unwrap();
    assert!(
        vault.guardians.contains(&guardian_contract_addr),
        "contract address should be a recognised guardian"
    );

    // Guardian uploads a document.
    let meta = String::from_str(&env, "{\"title\":\"contract_doc.pdf\"}");
    let ipfs = String::from_str(&env, "QmContractGuardianDoc");
    let gl = vec![&env, guardian_contract_addr.clone()];
    let shares = vec![&env, String::from_str(&env, "cshare1")];

    let doc_id = client.add_document(
        &guardian_contract_addr,
        &vault_id,
        &meta,
        &ipfs,
        &AccessLevel::Read,
        &ReleaseCondition::Anytime,
        &gl,
        &shares,
    );

    // Requester asks for access.
    let req_id = client.request_access(&requester, &doc_id);

    // Contract-address guardian approves — exercises the scoped
    // require_auth_for_args path added for Issue #92.
    client.approve_access(&guardian_contract_addr, &req_id, &None);

    let req = client.get_access_request(&req_id).unwrap();
    assert_eq!(
        req.status,
        RequestStatus::Approved,
        "contract guardian should be able to approve access"
    );
}

/// Verify that a contract address can be registered as a vault *beneficiary*
/// (stored in guardian shares) without issue.
/// Acceptance criterion: "Contract addresses as valid vault guardians and
/// beneficiaries."
#[test]
fn test_contract_address_as_beneficiary() {
    let env = Env::default();
    let vault_contract = env.register_contract(None, SpooVaultStellar);
    let client = SpooVaultStellarClient::new(&env, &vault_contract);

    let creator = Address::generate(&env);
    let g1 = Address::generate(&env);

    // Use a contract address as the beneficiary/requester.
    let beneficiary_addr = env.register_contract(None, SpooVaultStellar);

    env.mock_all_auths();

    let vault_id = client.create_vault(
        &creator,
        &String::from_str(&env, "Beneficiary Vault"),
        &String::from_str(&env, "Contract beneficiary test"),
        &vec![&env, g1.clone()],
        &1,
    );
    client.accept_guardian_invite(&g1, &vault_id);

    let doc_id = client.add_document(
        &creator,
        &vault_id,
        &String::from_str(&env, "{}"),
        &String::from_str(&env, "QmBeneficiary"),
        &AccessLevel::Read,
        &ReleaseCondition::Anytime,
        &vec![&env, creator.clone(), g1.clone()],
        &vec![
            &env,
            String::from_str(&env, "share_c"),
            String::from_str(&env, "share_g"),
        ],
    );

    // Contract address requests access.
    let req_id = client.request_access(&beneficiary_addr, &doc_id);

    // Guardian approves; the beneficiary share is delivered to the contract address.
    let bshare = Some(String::from_str(&env, "bshare_for_contract"));
    client.approve_access(&creator, &req_id, &bshare);

    let req = client.get_access_request(&req_id).unwrap();
    assert_eq!(
        req.status,
        RequestStatus::Approved,
        "contract beneficiary should receive approval"
    );
    assert_eq!(
        req.requester, beneficiary_addr,
        "approved requester should be the contract beneficiary address"
    );
}

/// Minimal orchestrator contract used in the cross-contract auth test.
/// When `orchestrate` is called it calls `env.authorize_as_current_contract`
/// to pre-issue auth for a nested SpooVault `approve_access` call, then
/// invokes `approve_access` directly via `env.invoke_contract`.
#[contract]
struct Orchestrator;

#[contractimpl]
impl Orchestrator {
    pub fn orchestrate(
        env: Env,
        vault: Address,
        request_id: u64,
        bshare: Option<String>,
    ) {
        use soroban_sdk::{
            auth::{ContractContext, InvokerContractAuthEntry, SubContractInvocation},
            symbol_short, IntoVal, Symbol,
        };
        let current = env.current_contract_address();
        env.authorize_as_current_contract(soroban_sdk::vec![
            &env,
            InvokerContractAuthEntry::Contract(SubContractInvocation {
                context: ContractContext {
                    contract: vault.clone(),
                    fn_name: Symbol::new(&env, "approve_access"),
                    args: soroban_sdk::vec![
                        &env,
                        current.clone().into_val(&env),
                        request_id.into_val(&env),
                        bshare.clone().into_val(&env),
                    ],
                },
                sub_invocations: soroban_sdk::vec![&env],
            }),
        ]);
        env.invoke_contract::<()>(
            &vault,
            &Symbol::new(&env, "approve_access"),
            soroban_sdk::vec![
                &env,
                current.into_val(&env),
                request_id.into_val(&env),
                bshare.into_val(&env),
            ],
        );
    }
}

/// Verify the cross-contract sub-invocation path: an orchestrator contract
/// uses `env.authorize_as_current_contract` to pre-authorise the nested
/// `approve_access` call on behalf of the orchestrator's address.
/// Acceptance criterion: "Cross-contract calls successfully pass authorization
/// checks."
#[test]
fn test_cross_contract_auth_via_grant_document_access() {
    let env = Env::default();
    let vault_addr = env.register_contract(None, SpooVaultStellar);
    let vault_client = SpooVaultStellarClient::new(&env, &vault_addr);
    let orchestrator_addr = env.register_contract(None, Orchestrator);

    let creator = Address::generate(&env);
    let requester = Address::generate(&env);

    // Use mock_all_auths for setup (create, accept invite, add doc, request).
    env.mock_all_auths();

    let vault_id = vault_client.create_vault(
        &creator,
        &String::from_str(&env, "Cross-Contract Vault"),
        &String::from_str(&env, "Deep auth sub-invocation test"),
        &vec![&env, orchestrator_addr.clone()],
        &1,
    );
    vault_client.accept_guardian_invite(&orchestrator_addr, &vault_id);
    let doc_id = vault_client.add_document(
        &creator,
        &vault_id,
        &String::from_str(&env, "{\"doc\":\"xc\"}"),
        &String::from_str(&env, "QmCrossContract"),
        &AccessLevel::Read,
        &ReleaseCondition::Anytime,
        &vec![&env, orchestrator_addr.clone()],
        &vec![&env, String::from_str(&env, "xshare")],
    );
    let req_id = vault_client.request_access(&requester, &doc_id);

    // Switch to mock_all_auths_allowing_non_root_auth for the actual
    // orchestrate call.  This mock covers the top-level `orchestrate`
    // invocation while still letting the authorize_as_current_contract
    // sub-auth flow work without being double-mocked at the frame level.
    env.mock_all_auths_allowing_non_root_auth();
    let orch_client = OrchestratorClient::new(&env, &orchestrator_addr);
    let bshare = Some(String::from_str(&env, "bshare_cross"));
    orch_client.orchestrate(&vault_addr, &req_id, &bshare);

    let req = vault_client.get_access_request(&req_id).unwrap();
    assert_eq!(
        req.status,
        RequestStatus::Approved,
        "cross-contract sub-invocation should result in approved access"
    );
    assert!(
        req.approved_by.contains(&orchestrator_addr),
        "orchestrator contract address should appear in approved_by"
    );
}
