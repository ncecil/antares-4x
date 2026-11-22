"""Check M1's vanilla economy tables against the existing open-moo-2 reference."""
import argparse
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
def read(path):
    with path.open("rb") as source:
        return tomllib.load(source)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, default=ROOT.parent / "open-moo-2")
    parser.add_argument("--pack", type=Path, default=ROOT / "data/vanilla")
    args = parser.parse_args()
    image_path = args.reference / "out/recon/analysis.bin"
    if not image_path.is_file():
        parser.exit(2, f"Missing reference image: {image_path}\n")
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(args.reference / "tools"))
    from native_turn import building_rules, production_rules, technology_rules

    image = image_path.read_bytes()
    buildings = building_rules(image)
    research = technology_rules(image)
    production = production_rules(image)
    errors = []

    def compare(rule, actual, expected):
        if actual != expected:
            errors.append(f"{rule}: Antares {actual!r}, reference {expected!r}")

    pack = read(args.pack / "buildings.toml")["buildings"]
    techs = read(args.pack / "techs.toml")["techs"]
    by_key = {t["id"]: t["application"] for t in techs}
    compare("indexed product coverage", sorted(b["original_product"] for b in pack), list(range(49)))
    for row in pack:
        idx = row["original_product"]
        compare(row["id"], (row["cost"], row["maintenance"], by_key.get(row.get("requires_tech"), 0)),
                (buildings.cost[idx], buildings.maintenance[idx], buildings.application[idx]))
    for tech in techs:
        idx = tech["application"]
        fields = [i for i, apps in enumerate(research.applications) if idx in apps]
        if fields:
            compare(tech["id"], tech["cost"], max(1, research.costs[fields[0]]))
    fixture = read(ROOT / "crates/antares-sim/tests/reference/m1.toml")
    for key, actual in fixture.items():
        compare(key, actual, list(getattr(production, key)))
    if errors:
        sys.exit("\n".join(errors))
    print(f"Matched {len(pack)} buildings, {len(techs)} research prices and "
          f"{sum(map(len, fixture.values()))} environmental table entries.")


if __name__ == "__main__":
    main()
