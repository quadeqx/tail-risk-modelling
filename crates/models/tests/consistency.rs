use btc_models::{Black, Heston, Merton, PricingModel};

const F: f64 = 100.0;

#[test]
fn heston_with_tiny_vol_of_vol_matches_black() {
    let sigma = 0.6;
    let heston = Heston::new(2.0, sigma * sigma, 0.05, 0.0, sigma * sigma).unwrap();
    let black = Black::new(sigma).unwrap();
    for &k in &[90.0, 100.0, 110.0] {
        let h = heston.call_price(F, k, 0.5, 0.0);
        let b = black.call_price(F, k, 0.5, 0.0);
        assert!((h - b).abs() < 0.05, "K={k}: heston {h} vs black {b}");
    }
}

#[test]
fn merton_with_negligible_jumps_matches_black() {
    let merton = Merton::new(0.6, 1e-10, 0.0, 0.1).unwrap();
    let black = Black::new(0.6).unwrap();
    let (m, b) = (merton.call_price(F, 105.0, 0.5, 0.02), black.call_price(F, 105.0, 0.5, 0.02));
    assert!((m - b).abs() < 1e-6, "{m} vs {b}");
}

#[test]
fn merton_forward_is_a_martingale() {
    // A call with K ≈ 0 is worth e^{-rT} E[F_T] = e^{-rT} F.
    let merton = Merton::new(0.5, 3.0, -0.1, 0.2).unwrap();
    let price = merton.call_price(F, 1e-8, 1.0, 0.03);
    assert!((price - F * (-0.03f64).exp()).abs() < 1e-6, "{price}");
}

#[test]
fn parity_holds() {
    let heston = Heston::new(2.0, 0.4, 0.8, -0.6, 0.4).unwrap();
    let (c, p) = (heston.call_price(F, 95.0, 0.25, 0.01), heston.put_price(F, 95.0, 0.25, 0.01));
    assert!((c - p - (-0.0025f64).exp() * (F - 95.0)).abs() < 1e-9);
}
