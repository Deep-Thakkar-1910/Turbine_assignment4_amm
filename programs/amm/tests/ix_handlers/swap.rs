use crate::*;

fn setup_pool_with_liquidity() -> (LiteSVM, Keypair, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey) {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();
    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let liquidity = 10_000_000u64;
    let user_ata_x = create_and_fund_ata(&mut svm, &payer, &mint_x, liquidity);
    let user_ata_y = create_and_fund_ata(&mut svm, &payer, &mint_y, liquidity);
    let user_lp = get_ata(&payer.pubkey(), &mint_lp);

    let deposit_ix = Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Deposit {
            amount: liquidity,
            max_x: liquidity,
            max_y: liquidity,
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
    send(&mut svm, &[deposit_ix], &payer, &[&payer]).unwrap();

    (svm, payer, mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y)
}

fn build_swap_ix(
    payer: &Keypair,
    amount: u64,
    min_out: u64,
    is_x: bool,
    mint_x: Pubkey,
    mint_y: Pubkey,
    config: Pubkey,
    vault_x: Pubkey,
    vault_y: Pubkey,
    user_ata_x: Pubkey,
    user_ata_y: Pubkey,
) -> Instruction {
    let treasury = amm::TREASURY;
    let treasury_ata_x = get_ata(&treasury, &mint_x);
    let treasury_ata_y = get_ata(&treasury, &mint_y);

    Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Swap {
            amount,
            min_out,
            is_x,
        }
        .data(),
        amm::accounts::Swap {
            signer: payer.pubkey(),
            config,
            mint_x,
            mint_y,
            vault_x,
            vault_y,
            user_ata_x,
            user_ata_y,
            treasury,
            treasury_ata_x,
            treasury_ata_y,
            token_program: token_program_id(),
            associated_token_program: ata_program_id(),
            system_program: system_program_id(),
        }
        .to_account_metas(None),
    )
}

#[test]
fn test_swap_x_for_y() {
    let (mut svm, payer, mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y) =
        setup_pool_with_liquidity();

    let swap_amount = 1_000_000u64;
    MintTo::new(&mut svm, &payer, &mint_x, &user_ata_x, swap_amount)
        .send()
        .unwrap();

    let vault_x_before = get_token_balance(&svm, &vault_x);
    let vault_y_before = get_token_balance(&svm, &vault_y);
    let user_y_before = get_token_balance(&svm, &user_ata_y);

    let ix = build_swap_ix(
        &payer, swap_amount, 1, true,
        mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y,
    );

    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "swap failed: {:?}", res.err());

    assert!(get_token_balance(&svm, &vault_x) > vault_x_before, "vault_x should increase");
    assert!(get_token_balance(&svm, &vault_y) < vault_y_before, "vault_y should decrease");
    assert!(get_token_balance(&svm, &user_ata_y) > user_y_before, "user should receive Y");

    // Fee = 1_000_000 * 100 / 10_000 = 10_000. Treasury = 10_000 * 5 / 100 = 500
    let treasury = amm::TREASURY;
    let treasury_ata_x = get_ata(&treasury, &mint_x);
    assert_eq!(get_token_balance(&svm, &treasury_ata_x), 500);
}

#[test]
#[should_panic]
fn test_swap_slippage_fails() {
    let (mut svm, payer, mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y) =
        setup_pool_with_liquidity();

    let swap_amount = 1_000_000u64;
    MintTo::new(&mut svm, &payer, &mint_x, &user_ata_x, swap_amount)
        .send()
        .unwrap();

    // min_out set impossibly high
    let ix = build_swap_ix(
        &payer, swap_amount, u64::MAX, true,
        mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y,
    );

    send(&mut svm, &[ix], &payer, &[&payer]).unwrap();
}

#[test]
fn test_swap_y_for_x_treasury() {
    let (mut svm, payer, mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y) =
        setup_pool_with_liquidity();

    let swap_amount = 1_000_000u64;
    MintTo::new(&mut svm, &payer, &mint_y, &user_ata_y, swap_amount)
        .send()
        .unwrap();

    let ix = build_swap_ix(
        &payer, swap_amount, 1, false,
        mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y,
    );

    let res = send(&mut svm, &[ix], &payer, &[&payer]);
    assert!(res.is_ok(), "swap Y->X failed: {:?}", res.err());

    // Fee = 1_000_000 * 100 / 10_000 = 10_000. Treasury = 10_000 * 5 / 100 = 500
    let treasury = amm::TREASURY;
    let treasury_ata_y = get_ata(&treasury, &mint_y);
    assert_eq!(get_token_balance(&svm, &treasury_ata_y), 500);

    // treasury_ata_x should not exist or be zero since no X fees were taken
    let treasury_ata_x = get_ata(&treasury, &mint_x);
    assert!(
        svm.get_account(&treasury_ata_x).is_none()
            || get_token_balance(&svm, &treasury_ata_x) == 0
    );
}

#[test]
fn test_treasury_accumulates_across_swaps() {
    let (mut svm, payer, mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y) =
        setup_pool_with_liquidity();

    let swap_amount = 1_000_000u64;
    // Fund enough for 3 swaps
    MintTo::new(&mut svm, &payer, &mint_x, &user_ata_x, swap_amount * 3)
        .send()
        .unwrap();

    for i in 1..=3u64 {
        let ix = build_swap_ix(
            &payer, swap_amount, 1, true,
            mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y,
        );
        let res = send(&mut svm, &[ix], &payer, &[&payer]);
        assert!(res.is_ok(), "swap {} failed: {:?}", i, res.err());
    }

    // Each swap: fee = 1_000_000 * 100 / 10_000 = 10_000, treasury = 500
    // After 3 swaps: treasury should have 1_500
    let treasury = amm::TREASURY;
    let treasury_ata_x = get_ata(&treasury, &mint_x);
    assert_eq!(get_token_balance(&svm, &treasury_ata_x), 1_500);
}

#[test]
fn test_vault_balance_accounts_for_treasury_fee() {
    let (mut svm, payer, mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y) =
        setup_pool_with_liquidity();

    let swap_amount = 1_000_000u64;
    MintTo::new(&mut svm, &payer, &mint_x, &user_ata_x, swap_amount)
        .send()
        .unwrap();

    let vault_x_before = get_token_balance(&svm, &vault_x);

    let ix = build_swap_ix(
        &payer, swap_amount, 1, true,
        mint_x, mint_y, config, vault_x, vault_y, user_ata_x, user_ata_y,
    );
    send(&mut svm, &[ix], &payer, &[&payer]).unwrap();

    let vault_x_after = get_token_balance(&svm, &vault_x);
    // Vault receives in_amount (1_000_000) but treasury_fee (500) is transferred out
    // Net vault increase = 1_000_000 - 500 = 999_500
    assert_eq!(vault_x_after - vault_x_before, swap_amount - 500);
}
