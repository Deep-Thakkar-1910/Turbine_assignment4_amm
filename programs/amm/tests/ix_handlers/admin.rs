use crate::*;

fn build_admin_ix(payer: &Keypair, config: Pubkey, data: Vec<u8>) -> Instruction {
    Instruction::new_with_bytes(
        amm::id(),
        &data,
        amm::accounts::UpdateConfig {
            authority: payer.pubkey(),
            config,
        }
        .to_account_metas(None),
    )
}

#[test]
fn test_lock_unlock_pool() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let ix = build_admin_ix(&payer, config, amm::instruction::LockPool { locked: true }.data());
    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "lock failed: {:?}", res.err());

    let config_account = svm.get_account(&config).unwrap();
    let config_state = amm::Config::try_deserialize(&mut &config_account.data[..]).unwrap();
    assert!(config_state.locked);

    // Deposit should fail while locked
    let user_ata_x = create_and_fund_ata(&mut svm, &payer, &mint_x, 1_000_000);
    let user_ata_y = create_and_fund_ata(&mut svm, &payer, &mint_y, 1_000_000);
    let user_lp = get_ata(&payer.pubkey(), &mint_lp);

    let deposit_ix = Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Deposit {
            amount: 1_000_000,
            max_x: 1_000_000,
            max_y: 1_000_000,
        }
        .data(),
        amm::accounts::Deposit {
            signer: payer.pubkey(),
            config,
            mint_x,
            mint_y,
            mint_lp,
            vault_x,
            vault_y,
            user_ata_x,
            user_ata_y,
            user_lp,
            token_program: token_program_id(),
            associated_token_program: ata_program_id(),
            system_program: system_program_id(),
        }
        .to_account_metas(None),
    );
    let res = send(&mut svm, &[deposit_ix], &payer, &[&payer]);
    assert!(res.is_err(), "deposit should fail when pool is locked");

    // Unlock
    let ix = build_admin_ix(&payer, config, amm::instruction::LockPool { locked: false }.data());
    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "unlock failed: {:?}", res.err());

    let config_account = svm.get_account(&config).unwrap();
    let config_state = amm::Config::try_deserialize(&mut &config_account.data[..]).unwrap();
    assert!(!config_state.locked);
}

#[test]
fn test_update_fee() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let new_fee = 500u16;
    let ix = build_admin_ix(&payer, config, amm::instruction::UpdateFee { fee: new_fee }.data());
    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "update_fee failed: {:?}", res.err());

    let config_account = svm.get_account(&config).unwrap();
    let config_state = amm::Config::try_deserialize(&mut &config_account.data[..]).unwrap();
    assert_eq!(config_state.fee, new_fee);
}

#[test]
fn test_transfer_authority() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let new_authority = Keypair::new();
    svm.airdrop(&new_authority.pubkey(), 1_000_000_000).unwrap();

    let ix = build_admin_ix(
        &payer,
        config,
        amm::instruction::TransferAuthority {
            new_authority: new_authority.pubkey(),
        }
        .data(),
    );
    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "transfer_authority failed: {:?}", res.err());

    let config_account = svm.get_account(&config).unwrap();
    let config_state = amm::Config::try_deserialize(&mut &config_account.data[..]).unwrap();
    assert_eq!(config_state.authority, Some(new_authority.pubkey()));

    // New authority works
    let ix = build_admin_ix(
        &new_authority,
        config,
        amm::instruction::LockPool { locked: true }.data(),
    );
    let res = send(&mut svm, &[ix], &new_authority, &[&new_authority]);
    assert!(res.is_ok(), "new authority should work: {:?}", res.err());
}

#[test]
fn test_remove_authority() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let ix = build_admin_ix(&payer, config, amm::instruction::RemoveAuthority {}.data());
    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "remove_authority failed: {:?}", res.err());

    let config_account = svm.get_account(&config).unwrap();
    let config_state = amm::Config::try_deserialize(&mut &config_account.data[..]).unwrap();
    assert_eq!(config_state.authority, None);
}

// --- Failing tests ---

#[test]
#[should_panic]
fn test_lock_pool_wrong_authority() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let impostor = Keypair::new();
    svm.airdrop(&impostor.pubkey(), 1_000_000_000).unwrap();

    let ix = build_admin_ix(
        &impostor,
        config,
        amm::instruction::LockPool { locked: true }.data(),
    );
    send(&mut svm, &[ix], &impostor, &[&impostor]).unwrap();
}

#[test]
#[should_panic]
fn test_update_fee_exceeds_max() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    // 10_001 basis points = 100.01%, exceeds MAX_FEE_BASIS_POINTS (10_000)
    let ix = build_admin_ix(&payer, config, amm::instruction::UpdateFee { fee: 10_001 }.data());
    send(&mut svm, &[ix], &payer, &[&payer]).unwrap();
}

#[test]
#[should_panic]
fn test_transfer_authority_wrong_signer() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let impostor = Keypair::new();
    svm.airdrop(&impostor.pubkey(), 1_000_000_000).unwrap();

    let ix = build_admin_ix(
        &impostor,
        config,
        amm::instruction::TransferAuthority {
            new_authority: impostor.pubkey(),
        }
        .data(),
    );
    send(&mut svm, &[ix], &impostor, &[&impostor]).unwrap();
}

#[test]
#[should_panic]
fn test_admin_after_authority_removed() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    // Remove authority
    let ix = build_admin_ix(&payer, config, amm::instruction::RemoveAuthority {}.data());
    send(&mut svm, &[ix], &payer, &[&payer]).unwrap();

    // Even the original authority can't do anything now
    let ix = build_admin_ix(&payer, config, amm::instruction::LockPool { locked: true }.data());
    send(&mut svm, &[ix], &payer, &[&payer]).unwrap();
}
