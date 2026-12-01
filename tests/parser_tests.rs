use rust_wrg_viewer::wrg::WrgDataset;

#[test]
fn parses_a_small_two_by_two_grid() {
    let text = concat!(
        "2 2 1000.0 2000.0 50\n",
        " GridPoint1000.0 2000.0 0.0 100 9.0 2.0 500.0 2 500 80 200 500 90 210\n",
        " GridPoint1050.0 2000.0 0.0 100 9.1 2.0 510.0 2 500 81 200 500 91 210\n",
        " GridPoint1000.0 2050.0 0.0 100 9.2 2.0 520.0 2 500 82 200 500 92 210\n",
        " GridPoint1050.0 2050.0 0.0 100 9.3 2.0 530.0 2 500 83 200 500 93 210\n",
    );

    let dataset = WrgDataset::parse(text).unwrap();
    assert_eq!(dataset.header.nx, 2);
    assert_eq!(dataset.header.ny, 2);
    assert_eq!(dataset.points.len(), 4);
    assert_eq!(dataset.points[0].sectors.len(), 2);
    assert!((dataset.points[0].sectors[0].frequency - 0.5).abs() < 1e-9);
    assert!((dataset.points[0].sectors[0].weibull_a - 8.0).abs() < 1e-9);
    assert!((dataset.points[0].sectors[0].weibull_k - 2.0).abs() < 1e-9);
    assert_eq!(dataset.point_at(1, 1).unwrap().x, 1050.0);
}
