#!/usr/bin/env python3
"""Contract tests for the Mylist Draft-07 schemas and canonical fixtures."""

import json
import unittest
from pathlib import Path

import jsonschema
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parents[1]
SCHEMAS = ROOT / "schemas"
DRAFT_07_URI = "http://json-schema.org/draft-07/schema#"


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


class MylistSchemaContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.base_path = SCHEMAS / "mylist-base.schema.json"
        cls.base = load_json(cls.base_path)
        cls.property = load_json(SCHEMAS / "mylist-property.schema.json")
        cls.query = load_json(SCHEMAS / "mylist-query.schema.json")
        base_for_validation = dict(cls.base)
        # The old resolver supplied this base URI explicitly. Keep relative
        # external refs equivalent without changing the schema documents.
        base_for_validation["$id"] = cls.base_path.as_uri()
        registry = Registry()
        for path, schema in (
            (cls.base_path, base_for_validation),
            (SCHEMAS / "mylist-property.schema.json", cls.property),
            (SCHEMAS / "mylist-query.schema.json", cls.query),
        ):
            registry = registry.with_resource(path.as_uri(), Resource.from_contents(schema))
        cls.base_validator = jsonschema.Draft7Validator(base_for_validation, registry=registry)
        cls.property_validator = jsonschema.Draft7Validator(cls.property)
        cls.query_validator = jsonschema.Draft7Validator(cls.query)

    def assert_valid(self, validator, instance):
        errors = sorted(validator.iter_errors(instance), key=lambda error: list(error.path))
        self.assertEqual([], errors, "unexpected validation errors: %s" % errors)

    def assert_invalid(self, validator, instance):
        self.assertTrue(any(validator.iter_errors(instance)), repr(instance))

    def property_contract_is_valid(self, instance):
        if any(self.property_validator.iter_errors(instance)):
            return False
        ids = [option["id"] for option in instance.get("options", [])]
        return len(ids) == len(set(ids))

    def test_canonical_json_validates_against_base_schema(self):
        json_fixture = load_json(SCHEMAS / "examples/mylist-base.example.json")
        self.assert_valid(self.base_validator, json_fixture)

    def test_base_view_kind_accepts_only_canonical_builtins(self):
        for kind in ("table", "list", "card", "kanban", "dashboard"):
            instance = load_json(SCHEMAS / "examples/mylist-base.example.json")
            instance["views"][0]["kind"] = kind
            if kind == "kanban":
                instance["views"][0]["group_by"] = {"property": "status"}
            if kind == "dashboard":
                instance["views"][0]["widgets"] = [{"id": "count", "kind": "count"}]
            self.assert_valid(self.base_validator, instance)
        for kind in ("tabl", "extension-view"):
            instance = load_json(SCHEMAS / "examples/mylist-base.example.json")
            instance["views"][0]["kind"] = kind
            self.assert_invalid(self.base_validator, instance)

    def test_formula_and_rollup_require_non_empty_expression_and_result_type(self):
        for property_type in ("formula", "rollup"):
            valid = {"type": property_type, "expression": "x", "result_type": "number"}
            self.assert_valid(self.property_validator, valid)
            for field in ("expression", "result_type"):
                invalid = dict(valid, **{field: ""})
                self.assert_invalid(self.property_validator, invalid)
            self.assert_invalid(self.property_validator, {"type": property_type, "expression": "x"})

    def test_select_option_ids_are_unique_at_contract_layer(self):
        duplicate_ids = {
            "type": "select",
            "options": [
                {"id": "todo", "label": "Todo"},
                {"id": "todo", "label": "Duplicate"},
            ],
        }
        # Draft-07 uniqueItems compares whole objects, so identity uniqueness
        # is deliberately enforced by this contract layer instead of claimed
        # by the schema alone.
        self.assertFalse(self.property_contract_is_valid(duplicate_ids))

    def test_search_modes_require_matching_non_empty_payloads(self):
        for mode in ("text", "keyword", "vector", "hybrid"):
            self.assert_invalid(self.query_validator, {"search": {"mode": mode}})
            self.assert_invalid(self.query_validator, {"search": {"mode": mode, "text": ""}})
        self.assert_invalid(self.query_validator, {"search": {"mode": "similar"}})
        self.assert_invalid(self.query_validator, {"search": {"mode": "similar", "document": ""}})
        self.assert_valid(self.query_validator, {"search": {"mode": "similar", "document": "doc-1"}})
        self.assert_valid(self.query_validator, {"search": {"mode": "hybrid", "text": "needle"}})
        self.assert_invalid(
            self.query_validator,
            {"search": {"mode": "hybrid", "text": "needle", "fields": [""]}},
        )

    def test_all_schemas_use_draft_07_definitions(self):
        schema_paths = sorted(SCHEMAS.glob("*.schema.json"))
        self.assertTrue(schema_paths, "schema glob must match at least one schema")
        for path in schema_paths:
            schema = load_json(path)
            self.assertEqual(DRAFT_07_URI, schema.get("$schema"), path)
            self.assertNotIn("$defs", schema, path)
            self.assertIn("definitions", schema, path)


if __name__ == "__main__":
    unittest.main()
