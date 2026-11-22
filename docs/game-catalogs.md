# Peoples, equipment and rule tables

Use these tables to answer two different design questions. A race choice changes *who can do what*. A content row sets *how much an eligible action costs or produces*. A player can know the price of a building without having the technology, site or time to build it. [Campaign design](game-design.md) · [Evidence and edition](game-design-audit.md#source-key)

## Race choices

The stock choices below use the installed 1.40b23 starting-player rows. Unlisted abilities have their ordinary value. “Attack” and “defense” on ships are combat ratings. Economy bonuses are per relevant resident unless otherwise indicated. AI setup can vary traits with difficulty. A portrait alone does not identify every trait on a rival generated that way.

| People | Government | Traits and a decision they change |
| --- | --- | --- |
| Alkari | Dictatorship | +50 ship defense and an Artifacts homeworld. Home scientists are valuable even before a laboratory. |
| Bulrathi | Dictatorship | High-G, +20 ship attack and +10 ground combat. Consider boarding and invasions where both races have otherwise similar technology. |
| Darlok | Dictatorship | +20 spying and Stealthy Ships. A neighbor's fleet detection and counterintelligence matter early. |
| Elerian | Feudalism | +25 ship defense, +20 ship attack, Telepathic and Omniscient. A cruiser can become a conquest force without a transport. |
| Gnolam | Dictatorship | +1 BC, Low-G, Fantastic Traders and Lucky. Product sales and early agreements can pay for gravity problems. |
| Human | Democracy | Charismatic. Good research, income, negotiations and assimilation encourage a large diplomatic network. |
| Klackon | Unification | +1 food and +1 production, Large homeworld, Uncreative. Rivals may be the only practical source for a missed application. |
| Meklar | Dictatorship | +2 production, Cybernetic. A frontier needs industrial output as well as food to sustain its workers. |
| Mrrshan | Dictatorship | +50 ship attack, Rich homeworld and Warlord. The home shipyard and extra command support an early beam fleet. |
| Psilon | Dictatorship | +2 research, Low-G, Large homeworld and Creative. Several applications can arrive together. The patch replaced the original Artifacts homeworld. |
| Sakkra | Feudalism | +100% growth, +1 food, −10 spying, Subterranean and Large homeworld. Population can finance expansion and eventually decide the Council. |
| Silicoid | Dictatorship | −50% growth, Lithovore, Repulsive and Tolerant. Harsh sites are viable without a food route, while losses of population are slow to replace. |
| Trilarian | Dictatorship | Aquatic and Trans-Dimensional. Ocean worlds make unusually good settlements and intervening space is less of an obstacle. |

Manual pp. 12–24, Patch § Version 1.3 Rules Changes. The rows are the 13 entries of `tools/native_starting_players.py` (rules_from_image, traits) interpreted through `src/simulation_records.h` (MooPlayerFields, race_traits), `tools/native_evolution.py` (rules_from_owner, text_from_owner) and `src/custom_race.c`. In vanilla, knowing the portrait also affects how a player recognizes that empire on the map and in an audience.

**Design a race.** Spend ten picks. Negative traits refund picks, up to ten picks' worth of disadvantages. Zero in a rating group is free. Choose one entry per group and exactly one government. In the table below the three costs line up with the three choices, from left to right. The edit screen allows a draft to go over budget. Accept requires a legal nonnegative balance. Unspent picks can increase final score. Evolutionary Mutation reopens selected choices with a further four picks and restrictions on changes to the existing race. [`docs/custom-race.md` §§ Costs, legality and refusal / Accept, Cancel and remembered selection, `tools/native_evolution.py` (EvolutionDraft).]

| Group | Available departures from ordinary | Pick costs |
| --- | --- | --- |
| Growth | −50%, +50%, +100% | −4, 3, 6 |
| Food per farmer | −0.5, +1, +2 food | −3, 4, 7 |
| Industry per worker | −1, +1, +2 PP | −3, 3, 6 |
| Science per scientist | −1, +1, +2 RP | −3, 3, 6 |
| Money per resident | −0.5, +0.5, +1 BC | −4, 5, 8 |
| Ship defense | −20, +25, +50 | −2, 3, 7 |
| Ship attack | −20, +20, +50 | −2, 2, 4 |
| Ground combat | −10, +10, +20 | −2, 2, 4 |
| Spying | −10, +10, +20 | −3, 3, 6 |

| Remaining choices and costs | Consequence to preserve |
| --- | --- |
| Feudalism −4, Dictatorship 0, Democracy 7, Unification 6 | Feudalism trades scientist output for cheap ships. Dictatorship benefits from barracks, has stronger defensive spies, and loses morale with its capital. Democracy boosts treasury and research, is more vulnerable to spies, and cannot eradicate. Unification boosts food and industry, resists spies, ignores ordinary morale, and assimilates slowly. |
| Low-G −5 / High-G 6, Aquatic 5, Subterranean 6 | Working gravity, ground survivability, climate productivity and capacity change. Low/High-G exclude each other. |
| Large Homeworld 1, Rich 2 / Poor −1, Artifacts 3 | Change the starting world's capacity, production per worker or science per scientist. Rich/Poor exclude each other. |
| Cybernetic 4 / Lithovore 10, Tolerant 10 | Change diet, repairs, population capacity and pollution exposure. Cybernetic and Lithovore exclude each other. Lithovore clears the farming choice. |
| Repulsive −6 / Charismatic 3, Fantastic Traders 4 | The first pair changes audience options, relations, recruitment and integration. Traders change food sales, Trade Goods and agreement yields. |
| Uncreative −4 / Creative 8 | Change which applications can be chosen or earned from a field. The traits exclude one another. |
| Telepathic 6, Lucky 3, Omniscient 3 | Conquest/boarding/diplomacy, selection for favorable or adverse events, and map information respectively. |
| Stealthy Ships 4, Trans-Dimensional 5, Warlord 4 | Detection, fleet mobility, or starting crew/garrison and empire command capacity. |

Government research upgrades Feudalism to Confederation, Dictatorship to Imperium, Democracy to Federation, and Unification to Galactic Unification. Revisit the colony and empire totals on the breakthrough turn. For example, Imperium boosts command by half and improves morale, while a Federation integrates a resident in two turns. Unlike the other governments, both Unification forms are insulated from capital-loss morale. [Manual pp. 134–135. `src/colony_production.c` (morale), `src/turn_empire.c` (player_costs), `src/turn_colonies.c` (assimilate), `tools/native_evolution.py` (rules_from_owner, bonus and cost arrays).]

## Looking up a rule

The original numeric readers below are in the pinned sibling checkout. Values can be inspected there without running its simulation. Labels reside in the owner's installation. Use the installed table and its consumer together. A sentinel, an Antaran-only weapon, a temporary state or an already-built structure should never enter a player's Build menu simply because it has an index.

| Design question | Table, unit and consumer |
| --- | --- |
| What is likely at a blue star in an old galaxy? | `tools/native_mapgen.py` (Rules, rules_from_image) names star-class, orbit, contents, mineral, gravity, size and climate distributions. Use the selection in `src/mapgen.c` and special locations in `src/galaxy.c`. Weights and thresholds are inputs to distinct draws. They cannot be multiplied as though all attributes were independent. |
| What can a workforce support? | `tools/native_turn.py` (building_rules, production_rules, population_rules) reads climate food and upkeep, size capacity and pollution, mineral yields, government and difficulty effects. Apply `src/population_capacity.c` and `src/colony_production.c`. See the [climate, size and mineral tables](game-economy.md). |
| What can I build here? | The 49 indexed product/building rows in `tools/native_turn.py` (BuildingRules) supply prerequisite application, raw PP and BC upkeep. Ships, refits, projects and population products have additional rules. `src/colony_buildings.c` determines site effects and replacement prices. Farm row 21 costs 60 PP and 2 BC base upkeep, Factory row 7 costs 60/1, Star Base row 40 costs 400/2. A Battle Station upgrading a Star Base deducts the old base's price. |
| What technology can I obtain next? | Eight disciplines (Biology, Chemistry, Computers, Construction, Force Fields, Physics, Power, Sociology). `tools/native_starting_technology.py` (StartingTechnologyRules) has 83 indexed field rows, four membership slots per field, the next field, prices in RP, and 212 indexed applications with their field and Strategic eligibility. Zeros and repeatable fields have special meanings. `src/starting_technology.c` and `src/turn_technology.c` determine offers, grants and the consequences of already knowing a member. |
| What equipment fits? | `tools/native_ship_design.py` (equipment_rule_cells, allocation_rule_cells, selection_rule_cells, cost_rule_cells) groups drive, fuel, computer, armor, shield, hull, weapon and special records. Look up a component's prerequisite, hull-specific space, raw price, mount/modification eligibility and exclusions, then apply miniaturization and price rules in `src/ship_design.c`. Raw fuel values run 0/4/6/9/12/255. The last entry represents unlimited supply. |
| What will a hit do? | `tools/native_strategic_combat.py` (rules, load_rules) supplies Quick damage, fire counts, shields and loaders. For Tactical, `docs/tactical-coverage.md` §§ Every weapon ID / special families maps all 46 weapon slots and the separate 40-device domain to attack, defense, timing or passive consumers. `tools/native_tactical_view.py` (full_rule_cells, installed_view_text) and the corresponding beam, missile, craft, special and ground routines identify thresholds and counters. Some records are empty or exclusive to monsters or Antares. |
| Who comes to work for me, and who acts against me? | `tools/native_officer_rules.py` (rules_from_owner), `src/officer_rules.c` and `docs/officer-offers.md` locate roster terms, experience, skills and price modifiers. `tools/native_turn.py` (spy_rules), `src/turn_ai_spies.c` and `src/audience.c` distinguish mission selection, detection, effects and diplomatic response. Personality, objective and stock race can be inspected in `tools/native_starting_players.py`. |
| Which events and exceptional opponents exist? | `tools/native_events.py` (rules), `docs/random-events.md`, `tools/native_nonplayer_ships.py` (rules) and `tools/native_antarans.py` (tables, deployment_rules) identify required worlds, eligibility, event effects, unique ships, attack/defense budgets and hull selection. For troops see `src/turn_ground_combat.c` (moo_colony_invasion_info) and `src/ground_round.c`. For Council/ending thresholds see `src/turn_council.c` and `src/turn_ending.c`. |

**Example lookup.** From Antares, run this with the reference's existing local analysis image and registered English install. It prints field, application, building and hull values. Change the two IDs to inspect another field or product. The code reads local files and requires no game process.

```bash
(cd ../open-moo-2 && python3 -B - <<'PY'
import sys
from pathlib import Path

sys.path.insert(0, "tools")
from native_colony_orders import building_names, technology_names
from native_ship_design import cost_rule_cells, equipment_rule_cells
from native_starting_technology import rules_from_image
from native_turn import building_rules

image = Path("out/recon/analysis.bin").read_bytes()
field, product = 22, 21
fields, apps = technology_names(image, 0)
tech = rules_from_image(image)
build = building_rules(image)
print(fields[field], tech.fields.costs[field], "RP, then", fields[tech.next_field[field]])
for app in tech.fields.applications[field]:
    if app:
        print(app, apps[app], "strategic flag", tech.strategic_application[app])
print(building_names(image, 0)[product], build.cost[product], "PP,",
      build.maintenance[product], "base BC, requires", apps[build.application[product]])
print("Hull space", list(equipment_rule_cells(image)[0].hull_space))
print("Base hull PP", list(cost_rule_cells(image)[0].hull_cost))
PY
)
```

Chemistry (22) costs 50 RP and leads to Advanced Metallurgy (9). Its four applications are Extended Fuel Tanks, Nuclear Missile, Standard Fuel Cells and Titanium Armor. Advanced Metallurgy costs 250 RP and can force a real choice between Deuterium Fuel Cells and Tritanium Armor. Hyper-Advanced field rows 75–82 start at 15,000 RP. Comparing those prices with the time-of-discovery and grant rules in [research choices](game-design.md#research-choices) predicts what happens after assigning the next scientist. The short labels in this guide identify decisions. The installed archives supply the original descriptions, art and sound.
