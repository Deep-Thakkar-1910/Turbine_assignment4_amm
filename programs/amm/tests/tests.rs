use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, program_pack::Pack},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    litesvm_token::{
        spl_token::state::{Account as TokenAccount, Mint},
        CreateAssociatedTokenAccount, CreateMint, MintTo,
    },
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::str::FromStr,
};

mod ix_handlers;

pub const SEED: u64 = 1;
pub const FEE: u16 = 100;

pub fn send(
    svm: &mut LiteSVM,
    ixs: &[Instruction],
    payer: &Keypair,
    signers: &[&Keypair],
) -> litesvm::types::TransactionResult {
    svm.expire_blockhash();
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
    svm.send_transaction(tx)
}

pub fn token_program_id() -> Pubkey {
    Pubkey::from_str("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA").unwrap()
}

pub fn ata_program_id() -> Pubkey {
    Pubkey::from_str("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL").unwrap()
}

pub fn system_program_id() -> Pubkey {
    anchor_lang::solana_program::system_program::id()
}

pub fn get_ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    let (ata, _) = Pubkey::find_program_address(
        &[owner.as_ref(), token_program_id().as_ref(), mint.as_ref()],
        &ata_program_id(),
    );
    ata
}

pub fn get_token_balance(svm: &LiteSVM, ata: &Pubkey) -> u64 {
    let account = svm.get_account(ata).unwrap();
    TokenAccount::unpack(&account.data).unwrap().amount
}

pub fn get_mint_supply(svm: &LiteSVM, mint: &Pubkey) -> u64 {
    let account = svm.get_account(mint).unwrap();
    Mint::unpack(&account.data).unwrap().supply
}

pub fn setup() -> (LiteSVM, Keypair, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey, Pubkey) {
    let program_id = amm::id();
    let payer = Keypair::new();
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!("../../../target/deploy/amm.so");
    svm.add_program(program_id, bytes).unwrap();
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();

    let mint_x = CreateMint::new(&mut svm, &payer)
        .decimals(6)
        .authority(&payer.pubkey())
        .send()
        .unwrap();

    let mint_y = CreateMint::new(&mut svm, &payer)
        .decimals(6)
        .authority(&payer.pubkey())
        .send()
        .unwrap();

    let (config, _) = Pubkey::find_program_address(
        &[b"CONFIG", &SEED.to_le_bytes(), mint_x.as_ref(), mint_y.as_ref()],
        &program_id,
    );

    let (mint_lp, _) = Pubkey::find_program_address(
        &[b"LP", config.as_ref()],
        &program_id,
    );

    let vault_x = get_ata(&config, &mint_x);
    let vault_y = get_ata(&config, &mint_y);

    (svm, payer, mint_x, mint_y, config, mint_lp, vault_x, vault_y)
}

pub fn initialize_pool(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint_x: Pubkey,
    mint_y: Pubkey,
    config: Pubkey,
    mint_lp: Pubkey,
    vault_x: Pubkey,
    vault_y: Pubkey,
) {
    let ix = Instruction::new_with_bytes(
        amm::id(),
        &amm::instruction::Initialize {
            seed: SEED,
            fee: FEE,
            authority: Some(payer.pubkey()),
        }
        .data(),
        amm::accounts::Initialize {
            signer: payer.pubkey(),
            mint_x,
            mint_y,
            mint_lp,
            vault_x,
            vault_y,
            config,
            token_program: token_program_id(),
            associated_token_program: ata_program_id(),
            system_program: system_program_id(),
        }
        .to_account_metas(None),
    );

    let res = send(svm, &[ix], payer, &[payer]);
    assert!(res.is_ok(), "initialize failed: {:?}", res.err());
}

pub fn create_and_fund_ata(
    svm: &mut LiteSVM,
    payer: &Keypair,
    mint: &Pubkey,
    amount: u64,
) -> Pubkey {
    CreateAssociatedTokenAccount::new(svm, payer, mint)
        .send()
        .unwrap();

    let ata = get_ata(&payer.pubkey(), mint);

    if amount > 0 {
        MintTo::new(svm, payer, mint, &ata, amount)
            .send()
            .unwrap();
    }

    ata
}
