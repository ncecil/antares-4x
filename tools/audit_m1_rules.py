"""Check M1's vanilla economy tables against the existing open-moo-2 reference."""
import argparse
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Application identities in the original, independent of Antares' configured costs.
APPLICATIONS = {
    "automated_factories": 22, "biospheres": 61, "hydroponic_farms": 87,
    "research_laboratory": 155, "deuterium_fuel_cells": 51, "fusion_drives": 72, "pollution_processor": 142,
}
PRODUCTS = {
    "automated_factory": 7, "biospheres": 15, "hydroponic_farm": 21,
    "marine_barracks": 22, "research_lab": 35, "star_base": 40, "pollution_processor": 32,
}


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
    compare("building coverage", {b["id"] for b in pack}, set(PRODUCTS))
    for row in pack:
        product = PRODUCTS.get(row["id"])
        if product is None:
            continue
        compare(row["id"], (row["original_product"], row["cost"], row["maintenance"]),
                (product, buildings.cost[product], buildings.maintenance[product]))
        if tech := row.get("requires_tech"):
            compare(f"{row['id']} unlock", APPLICATIONS.get(tech), buildings.application[product])

    techs = read(args.pack / "techs.toml")["techs"]
    compare("research coverage", {t["id"] for t in techs}, set(APPLICATIONS))
    for tech in techs:
        application = APPLICATIONS.get(tech["id"])
        if application is None:
            continue
        fields = [i for i, apps in enumerate(research.applications) if application in apps]
        compare(f"{tech['id']} field cost", [tech["cost"]], [research.costs[i] for i in fields])

    fixture = read(ROOT / "crates/antares-sim/tests/reference/m1.toml")
    for key, actual in fixture.items():
        compare(key, actual, list(getattr(production, key)))
    if errors:
        sys.exit("\n".join(errors))
    print(f"Matched {len(pack)} buildings, {len(techs)} research prices and "
          f"{sum(map(len, fixture.values()))} environmental table entries.")


if __name__ == "__main__":
    main()
