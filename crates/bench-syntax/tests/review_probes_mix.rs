//! Reviewer probe (review-syntax46): mixed nesting shapes (strings holding lambdas holding types
//! holding blocks) on a 1 MiB stack, since the depth cap counts levels but frames differ in size.

use bench_syntax::parse;

#[test]
fn mixed_nesting_fits_one_mib() {
    let n = 5000;
    let units = [
        "\"{(a: [Set<(int) -> ",
        "\"{(a) => {\nlet b = ",
        "\"{if a { [",
        "\"{match a { .b => (",
        "(a) => if a { try -(",
        "\"{[(a, ",
        "\"{f(x: \"{",
        "(a: (int, [int max 3]?) -> ",
        "\"{(a) => (b) => {\nwhile a {\nif b {\nlet c = ",
    ];
    let mut shapes: Vec<String> = units
        .iter()
        .map(|u| format!("bench 1\nlet X = {}\n", u.repeat(n)))
        .collect();
    shapes.push(format!("bench 1\nlet X = {}\n", units.concat().repeat(n)));
    shapes.push(format!("bench 1\nfn f() {{\n{}\n", units.concat().repeat(n)));
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            for s in &shapes {
                let p = parse(s);
                assert!(!p.ok());
            }
        })
        .expect("spawn")
        .join()
        .expect("overflowed 1 MiB or panicked");
}
