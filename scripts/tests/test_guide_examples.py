"""Check the published scene examples and the marker contract."""

import fnmatch
import json

import pytest

from scripts.guide_examples import GUIDE, commands, examples


@pytest.mark.parametrize("damage", ["unmarked", "missing", "duplicate", "unterminated"])
def test_invalid_fence(damage):
    """Reject ambiguous markers even if the remaining document is valid."""
    marker = "<!-- tested-example: sample -->"
    valid = f"{marker}\n```sh\nmake demo\n```"
    assert examples(valid) == {"sample": "make demo"}
    broken = {
        "unmarked": valid.removeprefix(marker),
        "missing": valid.replace("sample", ""),
        "duplicate": f"{valid}\n{valid}",
        "unterminated": valid.removesuffix("```"),
    }
    with pytest.raises(ValueError):
        examples(broken[damage])


def test_scene_tools_agree():
    """The validator, editor and publisher must target the same scene version."""
    guide = examples(GUIDE.read_text(encoding="utf-8"))
    write, check = commands("scene-schema-publisher")
    assert write[-4] == "--write" and check[-4] == "--check"
    assert write[-3:] == check[-3:]
    directory, flag, version = write[-3:]
    assert flag == "--expect-version"
    schema = f"{directory}/scene-document-{version}.schema.json"
    (validator,) = commands("scene-schema-validation")
    assert validator[:-1] == [
        "uvx", "--from", "check-jsonschema==0.38.0", "check-jsonschema",
        "--schemafile", schema,
    ]
    scene = validator[-1]
    root = GUIDE.parents[1]
    assert (root / schema).is_file()
    assert (root / scene).is_file()
    (association,) = json.loads(guide["scene-schema-editor"])["json.schemas"]
    assert association["url"] == f"./{schema}"
    assert any(fnmatch.fnmatch(scene, pattern) for pattern in association["fileMatch"])
    assert commands("scene-check")[0][-1] == scene
    assert commands("demo-launch") == [["make", "demo"], ["make", "demo", "DEMO=empty"]]
