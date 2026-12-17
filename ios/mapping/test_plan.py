"""The recorder uses each README row and step number as a stable scenario ID."""
from pathlib import Path
import re
import unittest

import record


class ScenarioTranslations(unittest.TestCase):
    def test_translated_plan_preserves_scenario_order_and_step_numbers(self):
        english = record.plan()
        translated = Path(__file__).with_name("README.tr.md").read_text()
        rows = re.findall(r"^\| ([A-Z]\d\d) \| ([^|]+) \|", translated, re.M)
        self.assertEqual(
            [(code, len(actions)) for code, actions in english.items()],
            [(code, len(actions.split(" › "))) for code, actions in rows],
        )
