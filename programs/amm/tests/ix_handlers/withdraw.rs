use crate::*;

fn setup_with_liquidity() -> (LiteSVM, Keypair, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey) {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let deposit_amount = 10_000_000u64;
    let user_ata_x = create_and_fund_ata(&mut svm, &payer, &mint_x, deposit_amount);
    let user_ata_y = create_and_fund_ata(&mut svm, &payer, &mint_y, deposit_amount);
    let user_lp = get_ata(&payer.pubkey(), &mint_lp);

    let deposit_ix = Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Deposit {
            amount: deposit_amount,
            max_x: deposit_amount,
            max_y: deposit_amount,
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
    assert!(res.is_ok(), "deposit failed: {:?}", res.err());

    (svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y, user_ata_x, user_ata_y, user_lp)
}

fn build_withdraw_ix(
    payer: &Keypair,
    amount: u64,
    min_x: u64,
    min_y: u64,
    mint_x: Pubkey,
    mint_y: Pubkey,
    config: Pubkey,
    mint_lp: Pubkey,
    vault_x: Pubkey,
    vault_y: Pubkey,
    user_ata_x: Pubkey,
    user_ata_y: Pubkey,
    user_lp: Pubkey,
) -> Instruction {
    Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Withdraw {
            amount,
            min_x,
            min_y,
        }
        .data(),
        amm::accounts::Withdraw {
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
    )
}

#[test]
fn test_withdraw_full() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y, user_ata_x, user_ata_y, user_lp) =
        setup_with_liquidity();

    let lp_balance = get_token_balance(&svm, &user_lp);
    let user_x_before = get_token_balance(&svm, &user_ata_x);
    let user_y_before = get_token_balance(&svm, &user_ata_y);

    let ix = build_withdraw_ix(
        &payer, lp_balance, 1, 1,
        mint_x, mint_y, config, mint_lp, vault_x, vault_y,
        user_ata_x, user_ata_y, user_lp,
    );

    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "withdraw failed: {:?}", res.err());

    assert_eq!(get_mint_supply(&svm, &mint_lp), 0);
    assert_eq!(get_token_balance(&svm, &user_lp), 0);
    assert_eq!(get_token_balance(&svm, &vault_x), 0);
    assert_eq!(get_token_balance(&svm, &vault_y), 0);
    assert_eq!(get_token_balance(&svm, &user_ata_x) - user_x_before, 10_000_000);
    assert_eq!(get_token_balance(&svm, &user_ata_y) - user_y_before, 10_000_000);
}

#[test]
fn test_withdraw_partial() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y, user_ata_x, user_ata_y, user_lp) =
        setup_with_liquidity();

    let lp_balance = get_token_balance(&svm, &user_lp);
    let half = lp_balance / 2;

    let ix = build_withdraw_ix(
        &payer, half, 1, 1,
        mint_x, mint_y, config, mint_lp, vault_x, vault_y,
        user_ata_x, user_ata_y, user_lp,
    );

    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "partial withdraw failed: {:?}", res.err());

    assert_eq!(get_mint_supply(&svm, &mint_lp), lp_balance - half);
    assert!(get_token_balance(&svm, &vault_x) > 0, "vault_x should still have tokens");
    assert!(get_token_balance(&svm, &vault_y) > 0, "vault_y should still have tokens");
}

#[test]
#[should_panic]
fn test_withdraw_slippage_fails() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y, user_ata_x, user_ata_y, user_lp) =
        setup_with_liquidity();

    // min_x and min_y set impossibly high
    let ix = build_withdraw_ix(
        &payer, 5_000_000, u64::MAX, u64::MAX,
        mint_x, mint_y, config, mint_lp, vault_x, vault_y,
        user_ata_x, user_ata_y, user_lp,
    );

    send(&mut svm, &[ix], &payer, &[&payer]).unwrap();
}
