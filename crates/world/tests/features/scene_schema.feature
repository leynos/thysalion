Feature: Published scene document schema

  Scenario Outline: The schema names the version it accepts
    Given the shipped fixture scene "bare-cell"
    When it is validated as version <major>.<minor>
    Then its identifier names document version 1.0
    And version acceptance is <accepted>

    Examples:
      | major | minor | accepted |
      | 1     | 0     | true     |
      | 1     | 1     | false    |
      | 2     | 0     | false    |

  Scenario Outline: Every shipped fixture scene validates
    Given the shipped fixture scene "<scene>"
    When it is validated against the committed schema
    Then validation succeeds

    Examples:
      | scene             |
      | bare-cell         |
      | keep-interior     |
      | market-town-block |
      | swamp-fragment    |

  Scenario: A malformed value is caught without the engine
    Given the corrupt fixture "run-length-overflow"
    When it is validated against the committed schema
    Then validation fails at or below "/voxels/0/payload"

  Scenario: A local rule is caught without the engine
    Given the corrupt fixture "unaligned-dimensions"
    When it is validated against the committed schema
    Then validation fails at or below "/dimensions"

  Scenario: A semantic fault is left to the loader
    Given the corrupt fixture "unknown-palette-index"
    When it is validated against the committed schema
    Then validation succeeds
    And loading the same document fails with "scene.voxels.unknown-palette-index"

  Scenario: Text that is not JSON is rejected
    Given the corrupt fixture "truncated-json"
    When it is validated against the committed schema
    Then the document is rejected as unparseable
