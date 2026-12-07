use super::*;

/// A shielded balance gain attributed to the transaction that caused it.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShieldedReceipt {
    pub(crate) transaction_hash: String,
    pub(crate) token_type: String,
    pub(crate) amount: String,
}

impl NativeWalletState {
    /// Spendable shielded value per token, as the balance snapshot reports it.
    pub(super) fn shielded_spendable(
        &self,
    ) -> Result<BTreeMap<String, u128>, MidnightRuntimeError> {
        let mut shielded = BTreeMap::<String, u128>::new();
        for (nullifier, coin) in self.shielded.coins.iter() {
            if self.shielded.pending_spends.contains_key(&nullifier) {
                continue;
            }
            add_balance(&mut shielded, serializable_hex(&coin.type_.0)?, coin.value);
        }
        for (_, coin) in self.shielded.pending_outputs.iter() {
            add_balance(&mut shielded, serializable_hex(&coin.type_.0)?, coin.value);
        }
        Ok(shielded)
    }

    /// Replays events one transaction at a time and reports each balance gain.
    /// Own sends net to zero: their inputs are already pending and their change already counted.
    // ponytail: O(transactions x coins) per batch; track coin deltas if catch-up batches get slow.
    pub(super) fn replay_shielded_receipts(
        &mut self,
        keys: &ZswapSecretKeys,
        events: &[Event<InMemoryDB>],
    ) -> Result<Vec<ShieldedReceipt>, MidnightRuntimeError> {
        let mut receipts = Vec::new();
        let mut before = self.shielded_spendable()?;
        for group in events.chunk_by(|a, b| a.source.transaction_hash == b.source.transaction_hash)
        {
            self.shielded = self
                .shielded
                .replay_events(keys, group.iter())
                .map_err(|_| MidnightRuntimeError::SyncGap)?;
            let after = self.shielded_spendable()?;
            for (token, value) in &after {
                let gain = value.saturating_sub(before.get(token).copied().unwrap_or(0));
                if gain > 0 {
                    receipts.push(ShieldedReceipt {
                        transaction_hash: serializable_hex(&group[0].source.transaction_hash)?,
                        token_type: token.clone(),
                        amount: gain.to_string(),
                    });
                }
            }
            before = after;
        }
        Ok(receipts)
    }
}
