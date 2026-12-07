use midnight_ledger::events::{EventDetails, EventSource, ZswapPreimageEvidence};
use midnight_ledger::structure::TransactionHash;

use super::*;

fn output(hash: u8, index: u64, owner: &ZswapSecretKeys, value: u128) -> Vec<u8> {
    let mut rng = StdRng::seed_from_u64(index);
    let coin = ShieldedCoinInfo::new(&mut rng, value, ShieldedTokenType(HashOutput([7; 32])));
    let recipient = Recipient::User(owner.coin_public_key());
    let event: Event<InMemoryDB> = Event {
        source: EventSource {
            transaction_hash: TransactionHash(HashOutput([hash; 32])),
            logical_segment: 0,
            physical_segment: 0,
        },
        content: EventDetails::ZswapOutput {
            commitment: coin.commitment(&recipient),
            preimage_evidence: ZswapPreimageEvidence::PublicPreimage { coin, recipient },
            contract: None,
            mt_index: index,
        },
    };
    let mut raw = Vec::new();
    tagged_serialize(&event, &mut raw).unwrap();
    serde_json::to_vec(
        &serde_json::json!({ "id": index + 1, "raw": hex::encode(raw), "protocolVersion": 8 }),
    )
    .unwrap()
}

#[test]
fn shielded_wire_reports_received_coins_by_transaction() {
    let mine = ZswapSecretKeys::from(ZswapSeed::from([2; 32]));
    let other = ZswapSecretKeys::from(ZswapSeed::from([9; 32]));
    let payloads = [
        output(0xaa, 0, &mine, 5),
        output(0xbb, 1, &other, 8),
        output(0xcc, 2, &mine, 3),
    ];
    let (state, receipts) = empty_state()
        .apply_batch_with_receipts("shielded-wire", &payloads, &[2; 32], &[3; 32])
        .unwrap();
    let token = "07".repeat(32);
    let receipt = |hash: &str, amount: &str| ShieldedReceipt {
        transaction_hash: hash.repeat(32),
        token_type: token.clone(),
        amount: amount.into(),
    };
    assert_eq!(receipts, vec![receipt("aa", "5"), receipt("cc", "3")]);
    assert_eq!(state.shielded_spendable().unwrap()[&token], 8);

    // Other streams never report receipts.
    let (_, none) = empty_state()
        .apply_batch_with_receipts("unshielded", &[], &[2; 32], &[3; 32])
        .unwrap();
    assert!(none.is_empty());
}
