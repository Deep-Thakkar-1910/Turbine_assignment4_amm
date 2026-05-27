use crate::*;

#[test]
fn test_initialize() {
    let (mut svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y) = setup();

    initialize_pool(&mut svm, &payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y);

    let config_account = svm.get_account(&config).unwrap();
    let config_state = amm::Config::try_deserialize(&mut &config_account.data[..]).unwrap();
    assert_eq!(config_state.seed, SEED);
    assert_eq!(config_state.fee, FEE);
    assert!(!config_state.locked);
    assert_eq!(config_state.authority, Some(payer.pubkey()));
    assert_eq!(config_state.mint_x, mint_x);
    assert_eq!(config_state.mint_y, mint_y);

    assert!(svm.get_account(&vault_x).is_some(), "vault_x not created");
    assert!(svm.get_account(&vault_y).is_some(), "vault_y not created");
    assert!(svm.get_account(&mint_lp).is_some(), "mint_lp not created");
    assert_eq!(get_mint_supply(&svm, &mint_lp), 0);
}
