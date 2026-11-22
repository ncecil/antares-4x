"""Read named gameplay outcomes from existing open-moo-2 DOS captures."""

import argparse
import json
from pathlib import Path

DOS_SHA256 = "7ae2ac2e5904ca330009af2827279d889906b0b9b7a8854c38eb707a56e955b5"


def read(root, name):
    with (root / name).open() as source:
        return json.load(source)


def cases(root, folder, filename="cases.json"):
    document = read(root, f"{folder}/{filename}")
    receipt = document if isinstance(document, dict) else read(root, f"{folder}/result.json")
    if receipt["reference_sha256"] != DOS_SHA256:
        raise ValueError(f"Different game edition in {folder}")
    rows = document["cases"] if isinstance(document, dict) else document
    return {row["name"]: row for row in rows}


def word(data, offset):
    return int.from_bytes(data[offset : offset + 2], "little", signed=True)


def number(state, name):
    return int.from_bytes(bytes.fromhex(state[name]), "little")


def check(label, observed, predicted):
    if observed != predicted:
        raise ValueError(f"{label}: predicted {predicted}, recorded {observed}")
    print(f"{label}: {observed}")


# Only the named outcomes are read. Layouts are in the reference's
# src/simulation_records.h (player, colony, ship) and strategic combat records.
def ships(state):
    data = bytes.fromhex(state["ships"])
    return [data[i * 129 : (i + 1) * 129] for i in range(number(state, "ship_count"))]


def raiders(state):
    return [(ship[16], word(ship, 101) - 500, ship[109]) for ship in ships(state)
            if ship[99] == 8 and ship[100] == 1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path, help="read-only open-moo-2 checkout")
    root = parser.parse_args().reference / "out"

    start = cases(root, "starting-fleet-oracle")["real-home-0"]
    check("Before opening fleet", len(ships(start["before"])), 0)
    check("Opening (type, owner, star)", [(s[17], s[99], word(s, 101)) for s in ships(start["after"])],
          [(0, 0, 1), (0, 0, 1), (1, 0, 1)])

    if read(root, "turn-empire-oracle/result.json")["reference_sha256"] != DOS_SHA256:
        raise ValueError("Different game edition in empire accounts")
    accounts = read(root, "turn-empire-oracle/case.json")
    player = bytes.fromhex(accounts["before"]["players"])
    pool, free = word(player, 0x36), word(player, 0x38)
    check("Freighters (total, free)", (pool, free), (8, 2))
    original = bytes.fromhex(accounts["original"]["players"])
    check("Freight BC", word(original, 0xBA), (pool - free) // 2)

    taxes = cases(root, "colony-orders-oracle/empire")
    for percent in range(0, 51, 10):
        colony = bytes.fromhex(taxes[f"tax-0-{percent}"]["after"]["colonies"])
        tax = 6 * percent // 100
        check(f"Tax {percent}% (PP left, BC, neighbor PP)",
              (word(colony, 0xE9), colony[0x127], word(colony, 361 + 0xE9)), (6 - tax, tax, 6))

    invasion = cases(root, "colony-assimilation-oracle")["assimilation-1"]
    before, after = (bytes.fromhex(invasion[key]["colonies"]) for key in ("before", "after"))
    check("Conquered resident and accumulated progress", (bool(word(before, 12) & 0x400), before[302]),
          (True, 239))
    check("After integration (conquered, progress, complete)",
          (bool(word(after, 12) & 0x400), after[302], after[303] == 4), (False, (239 + 30) % 240, True))

    combat = cases(root, "strategic-combat-oracle", "reference.json")
    for shield, damage, expected in [(1, 3, 2), (7, 7, 1), (7, 400, 100)]:
        case = combat[f"damage-{shield}-{damage}-0-100"]
        offset = 33 * case["source"]
        target = bytes.fromhex(case["after"])[offset : offset + 33]
        check(f"Quick hit {damage}, shield {shield} (damage, marked lost)",
              (word(target, 31), target[6] == 1), (expected, expected >= 100))

    deployment = cases(root, "antaran-deployment-oracle", "reference.json")
    check("Empty stock", raiders(deployment["deploy-empty-stock"]["after"]), [])
    check("Two of each class (hull, target, ETA)", raiders(deployment["deploy-mixed-largest-first"]["after"]),
          [(hull, 7, 6) for hull in (4, 4, 3, 3, 2, 2)])

    replay = read(root, "battle-boundary/search/reload/fresh-load-turns-46/case.json")
    if replay["reference_sha256"] != DOS_SHA256 or not replay["complete"]:
        raise ValueError("Unexpected edition or incomplete turn recording")
    loaded = replay["after"]
    colonies = bytes.fromhex(loaded["colonies"])
    players = bytes.fromhex(loaded["players"])
    for owner in range(2):
        colony = colonies[owner * 361 : (owner + 1) * 361]
        player = players[owner * 3753 : (owner + 1) * 3753]
        check(f"Empire {owner} colony (owner, Star Base, Station, Fortress)",
              (colony[0], colony[0x15E], colony[0x13E], colony[0x15F]), (owner, 1 - owner, 0, 0))
        check(f"Empire {owner} Warlord and known command communications",
              (player[0x8BD], any(player[0x117 + app] == 3 for app in (91, 176, 180))), (0, False))
        check(f"Empire {owner} command capacity", word(player, 0x3A), 5 + colony[0x15E])
    by_date = {number(turn["after"], "stardate"): turn["after"] for turn in replay["turns"]}
    if sorted(by_date) != list(range(35133, 35179)):
        raise ValueError("Missing date in the 46-turn recording")
    for date, expected in [(35156, (12, 6)), (35157, (11, 4))]:
        colony = bytes.fromhex(by_date[date]["colonies"])[361:]
        check(f"Industrial accident at {date / 10:.1f} (millions, marines)",
              (colony[10], colony[0x130]), expected)
    stock = bytes.fromhex(by_date[35177]["global_199174"])
    available = [word(stock, 24 + 2 * i) - word(stock, 42 + 2 * i) for i in range(5)]
    check("Undeployed Antaran stock before launch", available, [3, 0, 0, 0, 0])
    check("Active raiders at 3517.7", raiders(by_date[35177]), [])
    check("Active raiders at 3517.8 (hull, target, ETA)", raiders(by_date[35178]), [(0, 1, 5)] * 3)


if __name__ == "__main__":
    main()
