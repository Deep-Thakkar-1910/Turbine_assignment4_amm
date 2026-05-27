use crate::*;

#[test]
fn test_deposit() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(
        &mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y,
    );

    let deposit_x = 1_000_000u64;
    let deposit_y = 1_000_000u64;
    let lp_amount = 1_000_000u64;

    let user_ata_x = create_and_fund_ata(&mut svm, &payer, &mint_x, deposit_x);
    let user_ata_y = create_and_fund_ata(&mut svm, &payer, &mint_y, deposit_y);
    let user_lp = get_ata(&payer.pubkey(), &mint_lp);

    let ix = Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Deposit {
            amount: lp_amount,
            max_x: deposit_x,
            max_y: deposit_y,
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

    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "deposit failed: {:?}", res.err());

    assert_eq!(get_token_balance(&svm, &vault_x), deposit_x);
    assert_eq!(get_token_balance(&svm, &vault_y), deposit_y);
    assert_eq!(get_token_balance(&svm, &user_ata_x), 0);
    assert_eq!(get_token_balance(&svm, &user_ata_y), 0);
    assert_eq!(get_mint_supply(&svm, &mint_lp), lp_amount);
    assert_eq!(get_token_balance(&svm, &user_lp), lp_amount);
}

#[test]
#[should_panic]
fn test_deposit_slippage_fails() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(
        &mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y,
    );

    // First deposit to seed the pool
    let user_ata_x = create_and_fund_ata(&mut svm, &payer, &mint_x, 10_000_000);
    let user_ata_y = create_and_fund_ata(&mut svm, &payer, &mint_y, 10_000_000);
    let user_lp = get_ata(&payer.pubkey(), &mint_lp);

    let seed_ix = Instruction::new_with_bytes(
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
    send(&mut svm, &[seed_ix], &payer, &[&payer]).unwrap();

    // Second deposit with max_x/max_y set too low -> slippage exceeded
    let ix = Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Deposit {
            amount: 500_000,
            max_x: 1,
            max_y: 1,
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

    send(&mut svm, &[ix], &payer, &[&payer]).unwrap();
}
