// SPDX-License-Identifier: Apache-2.0
//! INV-013: the unchanged `sep41-core` runner against the Stellar Asset Contract
//! as implemented by the soroban-env-host that soroban-sdk 25.3.2 links (SDF's
//! SEP-41 reference implementation). Holders are contract addresses because
//! `G...` holders of a SAC need trustlines, which testutils does not create.
//! Not covered here: muxed destinations (contract addresses cannot be muxed),
//! clawback (needs issuer flags), `total_supply` (the SAC has none).

use proptest::prelude::*;
use sik_token_invariants_harness::{run_actions, runner::strategies, Action, Sut};
use soroban_sdk::{
    testutils::{Address as _, EnvTestConfig},
    token::StellarAssetClient,
    Address, Env,
};

fn deploy_sac() -> Sut {
    let env = Env::new_with_config(EnvTestConfig { capture_snapshot_at_drop: false });
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let contract = sac.address();
    Sut::new(env, contract, |env, c, to, amount| StellarAssetClient::new(env, c).try_mint(to, &amount).is_ok_and(|r| r.is_ok()), None)
        .with_contract_actors()
}

#[test]
fn sac_fixed_sequence() {
    let sut = deploy_sac();
    run_actions(
        &sut,
        &[
            Action::Mint { to: 0, amount: 100 },
            Action::Transfer { from: 0, to: 1, amount: 101 },
            Action::Transfer { from: 0, to: 0, amount: 30 },
            Action::Transfer { from: 0, to: 1, amount: 0 },
            Action::Approve { from: 0, spender: 3, amount: 50, expires_in: 10 },
            Action::TransferFrom { spender: 3, from: 0, to: 2, amount: 20 },
            Action::Advance { ledgers: 11 },
            Action::TransferFrom { spender: 3, from: 0, to: 2, amount: 1 },
            Action::Approve { from: 0, spender: 3, amount: 1, expires_in: -1 },
            Action::Approve { from: 0, spender: 3, amount: 0, expires_in: -1 },
            Action::Burn { from: 2, amount: 5 },
            Action::Transfer { from: 0, to: 1, amount: -1 },
        ],
    )
    .unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 16, ..ProptestConfig::default() })]
    #[test]
    fn sac_sep41_core_invariants_hold(actions in strategies::sequence()) {
        let sut = deploy_sac();
        run_actions(&sut, &actions).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }
}
